//! GPU information for the server a run uses.
//!
//! Detection is deliberately best-effort: a missing or stuck `nvidia-smi` must not
//! prevent a task from running. Callers can inject a detector through [`resolve`],
//! which also keeps tests independent of the machine's GPU drivers.

use std::sync::OnceLock;
use std::time::{Duration, Instant};

use crate::config::HardwareConfig;

/// The GPU, total VRAM and system RAM known for a server.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hardware {
    pub gpu: Option<String>,
    pub vram_gb: Option<u32>,
    /// System RAM in GiB, rounded to the nearest GiB, when known.
    pub ram_gb: Option<u32>,
}

/// Parse the output of `nvidia-smi --query-gpu=name,memory.total`.
///
/// Memory is reported in MiB. With several GPUs, the first name is annotated
/// with the count and all of their memory is added together.
pub fn parse_nvidia_smi(output: &str) -> Option<Hardware> {
    let mut names = Vec::new();
    let mut total_mib = 0_u64;
    for line in output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
    {
        let (name, memory) = line.rsplit_once(',')?;
        let name = name.trim();
        let name = name
            .strip_prefix('"')
            .and_then(|name| name.strip_suffix('"'))
            .unwrap_or(name)
            .trim();
        if name.is_empty() {
            return None;
        }
        let mib = memory.trim().parse::<u64>().ok()?;
        total_mib = total_mib.checked_add(mib)?;
        names.push(name.to_string());
    }
    let first = names.first()?;
    let gpu = if names.len() == 1 {
        first.clone()
    } else {
        format!("{first} x{}", names.len())
    };
    // Round to the nearest GiB without going through floating point.
    let vram_gb = total_mib.checked_add(512)? / 1024;
    Some(Hardware {
        gpu: Some(gpu),
        vram_gb: Some(u32::try_from(vram_gb).ok()?),
        ram_gb: None,
    })
}

/// Parse `MemTotal:` out of `/proc/meminfo` content. The value is in kB; it is rounded to
/// the nearest GiB (Linux reports the usable total, so 32 GB may come out as 31: it is
/// recorded as measured, not padded to the installed size).
pub fn parse_meminfo(text: &str) -> Option<u32> {
    let kb = text.lines().find_map(|line| {
        let (key, rest) = line.split_once(':')?;
        (key.trim() == "MemTotal")
            .then(|| rest.split_whitespace().next()?.parse::<u64>().ok())
            .flatten()
    })?;
    gib_from_bytes(kb.checked_mul(1024)?)
}

/// Bytes rounded to the nearest GiB.
fn gib_from_bytes(bytes: u64) -> Option<u32> {
    u32::try_from(bytes.checked_add(1 << 29)? >> 30).ok()
}

/// This computer's system RAM in GiB, or `None` when unknown: Windows uses
/// `GlobalMemoryStatusEx`, Linux reads `/proc/meminfo`, other operating systems are unknown.
pub fn detect_ram() -> Option<u32> {
    #[cfg(target_os = "windows")]
    {
        #[repr(C)]
        struct MemoryStatusEx {
            length: u32,
            _memory_load: u32,
            total_phys: u64,
            _avail_phys: u64,
            total_page_file: u64,
            _avail_page_file: u64,
            total_virtual: u64,
            _avail_virtual: u64,
            _avail_extended: u64,
        }
        unsafe extern "system" {
            fn GlobalMemoryStatusEx(info: *mut MemoryStatusEx) -> i32;
        }
        let mut info = MemoryStatusEx {
            length: std::mem::size_of::<MemoryStatusEx>() as u32,
            _memory_load: 0,
            total_phys: 0,
            _avail_phys: 0,
            total_page_file: 0,
            _avail_page_file: 0,
            total_virtual: 0,
            _avail_virtual: 0,
            _avail_extended: 0,
        };
        if unsafe { GlobalMemoryStatusEx(&mut info) } == 0 {
            return None;
        }
        gib_from_bytes(info.total_phys)
    }
    #[cfg(target_os = "linux")]
    {
        std::fs::read_to_string("/proc/meminfo")
            .ok()
            .and_then(|text| parse_meminfo(&text))
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        None
    }
}

/// Whether `base_url` names a server on this computer.
///
/// An unparseable URL is treated as remote. That is the safe choice: only an
/// explicitly local address may trigger detection of this computer's GPU.
pub fn is_local(base_url: &str) -> bool {
    let Ok(url) = reqwest::Url::parse(base_url) else {
        return false;
    };
    let Some(host) = url.host_str() else {
        return false;
    };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    if host.eq_ignore_ascii_case("localhost") || host == "::1" || host == "0.0.0.0" {
        return true;
    }
    host.strip_prefix("127.").is_some_and(|rest| {
        let parts: Vec<_> = rest.split('.').collect();
        parts.len() == 3 && parts.iter().all(|part| part.parse::<u8>().is_ok())
    })
}

/// Combine configured hardware with detection for a local server.
///
/// Configured fields win individually. A remote server never calls `detect`:
/// its GPU is not this computer's GPU, and its RAM is not this computer's RAM.
/// Explicit values already in the config are still retained, since they describe
/// the server the user configured. RAM is detected even when the GPU is known:
/// `detect` must not depend on nvidia-smi having succeeded.
pub fn resolve(
    cfg: &HardwareConfig,
    base_url: &str,
    detect: impl FnOnce() -> Option<Hardware>,
) -> Hardware {
    let configured = Hardware {
        gpu: (!cfg.gpu.trim().is_empty()).then(|| cfg.gpu.trim().to_string()),
        vram_gb: (cfg.vram_gb != 0).then_some(cfg.vram_gb),
        ram_gb: (cfg.ram_gb != 0).then_some(cfg.ram_gb),
    };
    if !is_local(base_url) {
        return configured;
    }
    if configured.gpu.is_some() && configured.vram_gb.is_some() && configured.ram_gb.is_some() {
        return configured;
    }
    let detected = detect().unwrap_or_default();
    Hardware {
        gpu: configured.gpu.or(detected.gpu),
        vram_gb: configured.vram_gb.or(detected.vram_gb),
        ram_gb: configured.ram_gb.or(detected.ram_gb),
    }
}

/// Detect once per process, including when detection fails.
///
/// The subprocess is polled rather than waited on indefinitely. Its output is
/// redirected to a temporary file so a full pipe cannot keep the wait stuck.
/// RAM detection is independent: a machine without an NVIDIA GPU still gets it.
pub fn detect() -> Option<Hardware> {
    static DETECTED: OnceLock<Option<Hardware>> = OnceLock::new();
    DETECTED
        .get_or_init(|| {
            let ram_gb = detect_ram();
            match detect_nvidia_smi() {
                Some(hardware) => Some(Hardware { ram_gb, ..hardware }),
                None => ram_gb.is_some().then_some(Hardware {
                    ram_gb,
                    ..Hardware::default()
                }),
            }
        })
        .clone()
}

fn detect_nvidia_smi() -> Option<Hardware> {
    use std::process::Stdio;

    static NEXT_FILE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let sequence = NEXT_FILE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "handdown-nvidia-smi-{}-{sequence}.out",
        std::process::id()
    ));
    let file = match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
    {
        Ok(file) => file,
        Err(_) => return None,
    };
    let mut command = std::process::Command::new("nvidia-smi");
    command
        .args([
            "--query-gpu=name,memory.total",
            "--format=csv,noheader,nounits",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::from(file))
        .stderr(Stdio::null());
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(_) => {
            let _ = std::fs::remove_file(&path);
            return None;
        }
    };

    let deadline = Instant::now() + Duration::from_secs(5);
    let succeeded = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Ok(None) | Err(_) => {
                let _ = child.kill();
                // Dropping the child handle is the non-blocking cleanup here;
                // waiting could itself hang on a stuck child.
                break false;
            }
        }
    };
    let output = if succeeded {
        std::fs::read_to_string(&path).ok()
    } else {
        None
    };
    let _ = std::fs::remove_file(&path);
    output.and_then(|text| parse_nvidia_smi(&text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_one_gpu() {
        let hardware = parse_nvidia_smi("NVIDIA GeForce RTX 5060 Ti, 16311\n").unwrap();
        assert_eq!(hardware.gpu.as_deref(), Some("NVIDIA GeForce RTX 5060 Ti"));
        assert_eq!(hardware.vram_gb, Some(16));
    }

    #[test]
    fn parses_two_gpus() {
        let hardware =
            parse_nvidia_smi("NVIDIA GeForce RTX 3090, 24576\nNVIDIA GeForce RTX 3090, 24576\n")
                .unwrap();
        assert_eq!(hardware.gpu.as_deref(), Some("NVIDIA GeForce RTX 3090 x2"));
        assert_eq!(hardware.vram_gb, Some(48));
    }

    #[test]
    fn garbage_is_none() {
        assert_eq!(parse_nvidia_smi("this is not nvidia-smi output"), None);
        assert_eq!(parse_nvidia_smi(""), None);
        assert_eq!(parse_nvidia_smi("GPU, not-a-number"), None);
    }

    #[test]
    fn parses_meminfo() {
        // 32 GB of installed RAM usually leaves slightly less usable (31 GiB recorded).
        let text = "MemTotal:       32857664 kB\nMemFree:        1234 kB\nMemAvailable:   23456 kB\nBuffers:        100 kB\n";
        assert_eq!(parse_meminfo(text), Some(31));
        // 31.6 GiB usable is nearer to 32 than to 31.
        assert_eq!(parse_meminfo("MemTotal:       33135002 kB\n"), Some(32));
        assert_eq!(parse_meminfo("MemTotal:       33554432 kB\n"), Some(32));
    }

    #[test]
    fn bytes_round_to_the_nearest_gib() {
        const GIB: u64 = 1 << 30;
        assert_eq!(gib_from_bytes(32 * GIB), Some(32));
        assert_eq!(gib_from_bytes(32 * GIB - GIB / 10), Some(32));
        assert_eq!(gib_from_bytes(31 * GIB + GIB / 3), Some(31));
    }

    #[test]
    fn meminfo_without_memtotal_is_none() {
        assert_eq!(parse_meminfo(""), None);
        assert_eq!(parse_meminfo("MemFree: 100 kB\n"), None);
        assert_eq!(parse_meminfo("MemTotal: not-a-number kB\n"), None);
    }

    #[test]
    fn remote_server_is_never_detected() {
        let result = resolve(
            &HardwareConfig::default(),
            "https://gpu.example.com/v1",
            || panic!("detection must not run for a remote server"),
        );
        assert_eq!(result, Hardware::default());
    }

    #[test]
    fn remote_server_uses_only_the_configured_ram() {
        let cfg = HardwareConfig {
            ram_gb: 32,
            ..HardwareConfig::default()
        };
        let result = resolve(&cfg, "http://10.0.0.5:47831/v1", || {
            panic!("detection must not run for a remote server")
        });
        assert_eq!(result.ram_gb, Some(32));
        assert_eq!(result.gpu, None);
    }

    #[test]
    fn config_wins_over_detection() {
        let cfg = HardwareConfig {
            gpu: "Configured GPU".into(),
            vram_gb: 0,
            ram_gb: 0,
        };
        let result = resolve(&cfg, "http://127.0.0.1:47831/v1", || {
            Some(Hardware {
                gpu: Some("Detected GPU".into()),
                vram_gb: Some(24),
                ram_gb: Some(32),
            })
        });
        assert_eq!(result.gpu.as_deref(), Some("Configured GPU"));
        assert_eq!(result.vram_gb, Some(24));
        assert_eq!(result.ram_gb, Some(32));
    }

    #[test]
    fn ram_is_detected_even_with_gpu_and_vram_configured() {
        let cfg = HardwareConfig {
            gpu: "Configured GPU".into(),
            vram_gb: 16,
            ram_gb: 0,
        };
        let result = resolve(&cfg, "http://127.0.0.1:47831/v1", || {
            Some(Hardware {
                ram_gb: Some(31),
                ..Hardware::default()
            })
        });
        assert_eq!(result.gpu.as_deref(), Some("Configured GPU"));
        assert_eq!(result.vram_gb, Some(16));
        assert_eq!(result.ram_gb, Some(31));
    }

    #[test]
    fn local_addresses_are_recognized() {
        for url in [
            "http://localhost:47831/v1",
            "http://127.0.0.1:47831/v1",
            "http://127.2.3.4:47831/v1",
            "http://[::1]:47831/v1",
            "http://0.0.0.0:47831/v1",
        ] {
            assert!(is_local(url), "{url}");
        }
        assert!(!is_local("https://example.com/v1"));
        assert!(!is_local("http://127.example.com/v1"));
    }
}
