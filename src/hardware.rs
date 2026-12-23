//! GPU information for the server a run uses.
//!
//! Detection is deliberately best-effort: a missing or stuck `nvidia-smi` must not
//! prevent a task from running. Callers can inject a detector through [`resolve`],
//! which also keeps tests independent of the machine's GPU drivers.

use std::sync::OnceLock;
use std::time::{Duration, Instant};

use crate::config::HardwareConfig;

/// The GPU and total VRAM known for a server.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hardware {
    pub gpu: Option<String>,
    pub vram_gb: Option<u32>,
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
    })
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
/// its GPU is not this computer's GPU. Explicit values already in the config
/// are still retained, since they describe the server the user configured.
pub fn resolve(
    cfg: &HardwareConfig,
    base_url: &str,
    detect: impl FnOnce() -> Option<Hardware>,
) -> Hardware {
    let configured = Hardware {
        gpu: (!cfg.gpu.trim().is_empty()).then(|| cfg.gpu.trim().to_string()),
        vram_gb: (cfg.vram_gb != 0).then_some(cfg.vram_gb),
    };
    if !is_local(base_url) {
        return configured;
    }
    if configured.gpu.is_some() && configured.vram_gb.is_some() {
        return configured;
    }
    let detected = detect().unwrap_or_default();
    Hardware {
        gpu: configured.gpu.or(detected.gpu),
        vram_gb: configured.vram_gb.or(detected.vram_gb),
    }
}

/// Detect once per process, including when detection fails.
///
/// The subprocess is polled rather than waited on indefinitely. Its output is
/// redirected to a temporary file so a full pipe cannot keep the wait stuck.
pub fn detect() -> Option<Hardware> {
    static DETECTED: OnceLock<Option<Hardware>> = OnceLock::new();
    DETECTED.get_or_init(detect_nvidia_smi).clone()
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
    fn remote_server_is_never_detected() {
        let result = resolve(
            &HardwareConfig::default(),
            "https://gpu.example.com/v1",
            || panic!("detection must not run for a remote server"),
        );
        assert_eq!(result, Hardware::default());
    }

    #[test]
    fn config_wins_over_detection() {
        let cfg = HardwareConfig {
            gpu: "Configured GPU".into(),
            vram_gb: 0,
        };
        let result = resolve(&cfg, "http://127.0.0.1:47831/v1", || {
            Some(Hardware {
                gpu: Some("Detected GPU".into()),
                vram_gb: Some(24),
            })
        });
        assert_eq!(result.gpu.as_deref(), Some("Configured GPU"));
        assert_eq!(result.vram_gb, Some(24));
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
