use std::sync::{Arc, Mutex};
use std::time::Duration;

use handdown::codegraph::{CodegraphPool, detect_command};
use handdown::config::{self, Config};
use handdown::config_cmd::{self, ConfigArgs};
use handdown::config_edit::{HardwareEdits, LlmEdits};
use handdown::llm::LlmClient;
use handdown::manager::TaskManager;
use handdown::progress::state_text;
use handdown::server::HanddownServer;
use handdown::server_kind::ServerKind;
use handdown::store::{STALE_CONFIRM_SECS, TaskStore, now_secs};
use handdown::wait::wait_all_on_disk;
use std::path::PathBuf;

use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use handdown::init::{self as setup, ALL_TARGETS, InitOptions};
use rmcp::ServiceExt;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, fmt};

/// MCP server that delegates coding tasks to a local LLM.
/// Without a subcommand it runs as a stdio MCP server (that is how clients start it).
#[derive(Parser)]
#[command(name = "handdown")]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Set up handdown for one project (Claude Code, Codex, Antigravity CLI). Never global.
    Init {
        /// Project directory (default: current directory; the git root above it is used).
        #[arg(long)]
        path: Option<PathBuf>,
        /// Comma-separated clients: claude,codex,antigravity (default: all).
        #[arg(long)]
        target: Option<String>,
        /// Verify command for .handdown.toml (default: detected from the project).
        #[arg(long)]
        verify: Option<String>,
        /// Also rewrite verify in an existing .handdown.toml.
        #[arg(long)]
        force: bool,
        /// Keep the repo clean: list every file init writes in .git/info/exclude and put the
        /// delegation guidance in client-local places instead of CLAUDE.md / AGENTS.md.
        #[arg(long)]
        local: bool,
        /// In a new git worktree: copy the setup of the main checkout (which used --local).
        #[arg(long, conflicts_with_all = ["verify", "target", "force", "local"])]
        from_main: bool,
    },
    /// Set this computer's server type, address, model and API key (asks when run in a terminal).
    Config {
        /// Server type: strata, basalt, ollama, llamacpp, lmstudio, vllm or other. Changing it resets
        /// the address to that type's usual one unless --base-url is given.
        #[arg(long)]
        server: Option<String>,
        /// Server address, e.g. http://100.64.0.5:47831/v1
        #[arg(long)]
        base_url: Option<String>,
        #[arg(long)]
        model: Option<String>,
        /// Use --api-key "" to clear it.
        #[arg(long)]
        api_key: Option<String>,
        /// Key for the local model's web search (Exa). Use --exa-key "" to clear it.
        #[arg(long)]
        exa_key: Option<String>,
        /// GPU name for [hardware]. Use --gpu "" to clear it.
        #[arg(long)]
        gpu: Option<String>,
        /// Total VRAM in GiB for [hardware]. Use --vram-gb 0 to clear it.
        #[arg(long)]
        vram_gb: Option<u32>,
        /// System RAM in GiB for [hardware]. Use --ram-gb 0 to clear it.
        #[arg(long)]
        ram_gb: Option<u32>,
        /// Print the current settings (the API key only as set / not set).
        #[arg(long)]
        show: bool,
    },
    /// Remove everything `init` added to this project.
    Uninit {
        #[arg(long)]
        path: Option<PathBuf>,
        #[arg(long)]
        target: Option<String>,
    },
    /// Print the delegation guidance (the text `init` puts in CLAUDE.md / AGENTS.md). The
    /// SessionStart hook that `init --local` adds for Claude Code runs this.
    Guidance,
    /// Block until delegated task(s) end, then print the report(s). Run it as a background
    /// command so the agent is woken when it finishes, instead of polling await_task.
    /// Exit codes: 0 = all ended, 2 = an unknown task id, 3 = --timeout-secs passed first.
    Wait {
        /// Task id(s) from delegate_task. With several, waits until all of them ended.
        #[arg(required = true)]
        task_ids: Vec<String>,
        /// Give up after this many seconds (default: wait as long as it takes).
        #[arg(long)]
        timeout_secs: Option<u64>,
    },
    /// Show what the runs recorded on this computer add up to: success rate, failure kinds,
    /// time per task and where the time went. The record holds no task text, code, commands
    /// or command output.
    Stats {
        /// Only runs that ended within this window, e.g. 30d or 12h (default: everything).
        #[arg(long)]
        last: Option<String>,
        /// Only tasks of this project (or its subfolders).
        #[arg(long)]
        project: Option<PathBuf>,
        /// Print the summary as JSON instead of text.
        #[arg(long)]
        json: bool,
        /// List the newest tasks instead of printing the summary.
        #[arg(long)]
        tasks: bool,
        /// Write a privacy-safe grouped JSON export, optionally to FILE (default:
        /// handdown-export.json in the current directory, overwritten).
        #[arg(
            long,
            value_name = "FILE",
            num_args = 0..=1,
            default_missing_value = "handdown-export.json",
            conflicts_with_all = ["json", "tasks"]
        )]
        export: Option<PathBuf>,
        #[command(subcommand)]
        command: Option<StatsCommand>,
    },
    /// The tested records of the models on this computer's GPU: public submissions from
    /// other users next to this computer's own runs. Nothing is sent or fetched.
    Models {
        /// List every GPU instead of only this computer's.
        #[arg(long)]
        all: bool,
        /// Split every task type into one entry per size.
        #[arg(long)]
        by_size: bool,
    },
}

#[derive(Subcommand)]
enum StatsCommand {
    /// Record what a reviewer observed after a delegated task finished.
    Mark {
        /// Task id from delegate_task.
        task_id: String,
        /// How the final result came about.
        #[arg(
            long,
            required_unless_present_any = ["task_type", "size", "shortfall_cause", "delegate_again"]
        )]
        delivery: Option<handdown::stats::Delivery>,
        /// Correct the task type recorded for its runs.
        #[arg(
            long = "type",
            required_unless_present_any = ["delivery", "size", "shortfall_cause", "delegate_again"]
        )]
        task_type: Option<handdown::stats::TaskType>,
        /// Correct the estimated task size recorded for its runs.
        #[arg(
            long,
            required_unless_present_any = ["delivery", "task_type", "shortfall_cause", "delegate_again"]
        )]
        size: Option<handdown::stats::TaskSize>,
        /// Main reason the task was not done right the first time: unclear_task,
        /// model_limit, task_too_large, verify_or_env or other.
        #[arg(
            long,
            required_unless_present_any = ["delivery", "task_type", "size", "delegate_again"]
        )]
        shortfall_cause: Option<handdown::stats::ShortfallCause>,
        /// Whether you would delegate a similar task again: yes, split or no.
        #[arg(
            long,
            required_unless_present_any = ["delivery", "task_type", "size", "shortfall_cause"]
        )]
        delegate_again: Option<handdown::stats::DelegateAgain>,
    },
}

/// Shown when someone runs the bare binary in a terminal instead of from an MCP client.
const TERMINAL_HINT: &str = "\
handdown is an MCP server: MCP clients (Claude Code, Codex, Antigravity) start it
and talk to it over stdin/stdout, so running it by hand just waits for a client.

To set it up for a project, run in that project:
  handdown init      register it with Claude Code, Codex and Antigravity CLI
  handdown uninit    remove that setup again
  handdown config    set the Strata address, model and API key for this computer

More: handdown --help";

/// The hint, plus a nudge to run `config` first when this computer has no config file yet.
fn terminal_hint(config_exists: bool) -> String {
    if config_exists {
        TERMINAL_HINT.to_string()
    } else {
        format!(
            "{TERMINAL_HINT}

No config file yet: run `handdown config` first to set the server address."
        )
    }
}

fn main() -> anyhow::Result<()> {
    // clap keeps the version texts as 'static strings; this runs once per process.
    let short: &'static str = Box::leak(handdown::version::build_id().into_boxed_str());
    let long: &'static str = Box::leak(handdown::version::long_version().into_boxed_str());
    let matches = Cli::command()
        .version(short)
        .long_version(long)
        .get_matches();
    let cli = Cli::from_arg_matches(&matches).unwrap_or_else(|e| e.exit());
    match cli.command {
        None => {
            // Clients always pipe stdin; a terminal means a person ran it by hand.
            if std::io::IsTerminal::is_terminal(&std::io::stdin()) {
                eprintln!("{}", terminal_hint(config::config_path().exists()));
                return Ok(());
            }
            serve()
        }
        Some(Command::Init {
            path,
            target,
            verify,
            force,
            local,
            from_main,
        }) => {
            if from_main {
                run_setup_from_main(path)
            } else {
                run_setup(true, path, target, verify, force, local)
            }
        }
        Some(Command::Uninit { path, target }) => {
            run_setup(false, path, target, None, false, false)
        }
        Some(Command::Config {
            server,
            base_url,
            model,
            api_key,
            exa_key,
            gpu,
            vram_gb,
            ram_gb,
            show,
        }) => run_config(
            server,
            base_url,
            model,
            api_key,
            exa_key,
            HardwareEdits {
                gpu,
                vram_gb,
                ram_gb,
            },
            show,
        ),
        Some(Command::Guidance) => {
            println!("{}", setup::markdown::guidance());
            Ok(())
        }
        Some(Command::Wait {
            task_ids,
            timeout_secs,
        }) => run_wait(task_ids, timeout_secs),
        Some(Command::Stats {
            last,
            project,
            json,
            tasks,
            export,
            command,
        }) => {
            if let Some(StatsCommand::Mark {
                task_id,
                delivery,
                task_type,
                size,
                shortfall_cause,
                delegate_again,
            }) = command
            {
                run_mark(
                    task_id,
                    handdown::stats::mark::JudgementEdits {
                        delivery,
                        task_type,
                        size,
                        shortfall_cause,
                        delegate_again,
                    },
                )
            } else {
                run_stats(last, project, json, tasks, export);
                Ok(())
            }
        }
        Some(Command::Models { all, by_size }) => run_models(all, by_size),
    }
}

#[tokio::main]
async fn run_config(
    server: Option<String>,
    base_url: Option<String>,
    model: Option<String>,
    api_key: Option<String>,
    exa_key: Option<String>,
    hardware: HardwareEdits,
    show: bool,
) -> anyhow::Result<()> {
    // Checked before anything is read or written; the error lists the valid types.
    let server = server
        .map(|s| s.parse::<ServerKind>())
        .transpose()
        .map_err(|e| anyhow::anyhow!("handdown config: {e}"))?;
    let args = ConfigArgs {
        edits: LlmEdits {
            base_url,
            model,
            api_key,
            server,
        },
        hardware,
        exa_key,
        show,
        interactive: std::io::IsTerminal::is_terminal(&std::io::stdin()),
    };
    let code = config_cmd::run(args, &mut std::io::stdin().lock(), &mut std::io::stdout()).await?;
    if code != 0 {
        std::process::exit(code);
    }
    Ok(())
}

fn run_wait(task_ids: Vec<String>, timeout_secs: Option<u64>) -> anyhow::Result<()> {
    let data_dir = config::data_dir();
    // The task state is kept in the project, so look upward from where we run first.
    let store = TaskStore::new(&data_dir)?.with_search_from(&std::env::current_dir()?);
    // The same id given twice is waited for (and printed) once.
    let mut ids: Vec<String> = Vec::new();
    for id in task_ids {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    // Test hooks only: poll faster than 2s, confirm a dead task sooner than 20s.
    let poll_ms = std::env::var("HANDDOWN_WAIT_POLL_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2000);
    let confirm_ms = std::env::var("HANDDOWN_WAIT_CONFIRM_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(STALE_CONFIRM_SECS * 1000);
    let end = wait_all_on_disk(
        &store,
        &ids,
        Duration::from_millis(poll_ms),
        timeout_secs.map(Duration::from_secs),
        Duration::from_millis(confirm_ms),
    );
    match end {
        Ok(all) => {
            let now = now_secs();
            let texts: Vec<String> = all.states.iter().map(|s| state_text(s, now)).collect();
            println!("{}", texts.join("\n\n"));
            if all.timed_out {
                std::process::exit(3);
            }
            Ok(())
        }
        Err(e) => {
            let places: Vec<String> = ids
                .iter()
                .flat_map(|id| store.searched_places(id))
                .map(|p| format!("  {}", p.display()))
                .collect();
            eprintln!(
                "handdown wait: {e}\nLooked in:\n{}\nRun this from the project directory (the task state lives in <project>/.handdown/). If it still cannot see these folders, an agent sandbox may be hiding them.",
                places.join("\n")
            );
            std::process::exit(2);
        }
    }
}

fn run_mark(task_id: String, edits: handdown::stats::mark::JudgementEdits) -> anyhow::Result<()> {
    let data_dir = config::data_dir();
    let store = handdown::store::TaskStore::new(&data_dir)?;
    match handdown::stats::mark(&store, &task_id, edits) {
        Ok(correction) => {
            let mut fields = Vec::new();
            if let Some(value) = correction.delivery {
                fields.push(format!("delivery={}", value.as_str()));
            }
            if let Some(value) = correction.task_type {
                fields.push(format!("type={}", value.as_str()));
            }
            if let Some(value) = correction.size {
                fields.push(format!("size={}", value.as_str()));
            }
            if let Some(value) = correction.shortfall_cause {
                fields.push(format!("shortfall_cause={}", value.as_str()));
            }
            if let Some(value) = correction.delegate_again {
                fields.push(format!("delegate_again={}", value.as_str()));
            }
            println!("marked {task_id}: {}", fields.join(", "));
            Ok(())
        }
        Err(e) => {
            eprintln!("handdown stats mark: {e}");
            std::process::exit(2);
        }
    }
}

fn run_stats(
    last: Option<String>,
    project: Option<PathBuf>,
    json: bool,
    tasks: bool,
    export_path: Option<PathBuf>,
) {
    // Checked before anything is read; the error says which forms are accepted.
    let since = match last.as_deref().map(handdown::stats::parse_last) {
        Some(Err(e)) => {
            eprintln!("handdown stats: {e}");
            std::process::exit(2);
        }
        Some(Ok(secs)) => Some(now_secs().saturating_sub(secs)),
        None => None,
    };
    let data_dir = config::data_dir();
    let path = handdown::stats::stats_path(&data_dir);
    let (records, skipped) = match handdown::stats::load(&path) {
        Ok(loaded) => loaded,
        Err(e) => {
            eprintln!("handdown stats: {e}");
            std::process::exit(1);
        }
    };
    // A project that no longer exists still matches its records by the text given.
    let project = project.map(|p| dunce::canonicalize(&p).unwrap_or(p));
    if tasks || export_path.is_some() {
        let corrections = match handdown::stats::load_corrections(
            &handdown::stats::corrections_path(&data_dir),
        ) {
            Ok((corrections, _)) => corrections,
            Err(e) => {
                eprintln!("handdown stats: {e}");
                std::process::exit(1);
            }
        };
        if export_path.is_some() {
            let exported =
                handdown::stats::export(&records, &corrections, since, project.as_deref());
            if exported.groups.is_empty() {
                if records.is_empty() {
                    println!("Nothing to export: no runs recorded ({}).", path.display());
                } else {
                    println!(
                        "Nothing to export: no tasks match the selected records ({} skipped).",
                        exported.skipped
                    );
                }
                return;
            }
            let output_path = export_path.unwrap_or_else(|| PathBuf::from("handdown-export.json"));
            let json = serde_json::to_string_pretty(&exported).unwrap_or_default();
            if let Err(e) = std::fs::write(&output_path, json + "\n") {
                eprintln!("handdown stats --export: {e}");
                std::process::exit(1);
            }
            print!("{}", handdown::stats::render_export(&exported));
            println!("{}", output_path.display());
            return;
        }
        print_tasks(&records, &corrections, since, project.as_deref());
        return;
    }
    let summary = handdown::stats::summarize(&records, since, project.as_deref(), skipped);
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&summary).unwrap_or_default()
        );
    } else if records.is_empty() && skipped == 0 {
        println!("No runs recorded yet ({}).", path.display());
    } else if summary.tasks == 0 {
        // The window or the filter excluded everything, or no line could be read.
        println!(
            "No runs match ({}; {} recorded, {skipped} unreadable).",
            path.display(),
            records.len()
        );
    } else {
        let window = last.as_deref();
        print!("{}", handdown::stats::render_text(&summary, window));
    }
}

fn print_tasks(
    records: &[handdown::stats::RunRecord],
    corrections: &[handdown::stats::Correction],
    since: Option<u64>,
    project: Option<&std::path::Path>,
) {
    let judgements = handdown::stats::apply(records, corrections);
    let mut latest: std::collections::HashMap<String, handdown::stats::RunRecord> =
        std::collections::HashMap::new();
    for record in records {
        let replace = latest.get(&record.id).is_none_or(|last| {
            record.run > last.run || (record.run == last.run && record.ended_at >= last.ended_at)
        });
        if replace {
            latest.insert(record.id.clone(), record.clone());
        }
    }
    let mut tasks: Vec<handdown::stats::RunRecord> = latest
        .into_values()
        .filter(|record| since.is_none_or(|since| record.ended_at >= since))
        .filter(|record| project.is_none_or(|project| record.project.starts_with(project)))
        .collect();
    tasks.sort_by(|a, b| b.ended_at.cmp(&a.ended_at).then_with(|| a.id.cmp(&b.id)));
    let rows: Vec<(String, String, String, String, String)> = tasks
        .into_iter()
        .take(20)
        .map(|record| {
            let delivery = judgements
                .get(&record.id)
                .and_then(|judgement| judgement.delivery)
                .map_or_else(
                    || "unconfirmed".to_string(),
                    |delivery| delivery.as_str().to_string(),
                );
            (
                record.id,
                format_datetime(record.ended_at),
                record.status.as_str().to_string(),
                delivery,
                record.project.display().to_string(),
            )
        })
        .collect();
    if rows.is_empty() {
        println!("No tasks to show.");
        return;
    }
    let id_width = rows.iter().map(|row| row.0.len()).max().unwrap_or(2).max(2);
    let date_width = rows
        .iter()
        .map(|row| row.1.len())
        .max()
        .unwrap_or(16)
        .max(16);
    let status_width = rows.iter().map(|row| row.2.len()).max().unwrap_or(6).max(6);
    let delivery_width = rows.iter().map(|row| row.3.len()).max().unwrap_or(8).max(8);
    println!("id  date  status  delivery  project");
    for (id, date, status, delivery, project) in rows {
        println!(
            "{id:<id_width$}  {date:<date_width$}  {status:<status_width$}  {delivery:<delivery_width$}  {project}",
            id_width = id_width,
            date_width = date_width,
            status_width = status_width,
            delivery_width = delivery_width,
        );
    }
}

/// `handdown models`: the tested records for this computer's GPU, public and local side by
/// side. The local records are read best-effort: unreadable ones are shown as skipped tasks.
fn run_models(all: bool, by_size: bool) -> anyhow::Result<()> {
    let config = Config::load()?;
    let hardware = handdown::hardware::resolve(
        &config.hardware,
        &config.llm.base_url,
        handdown::hardware::detect,
    );
    let data_dir = config::data_dir();
    // Missing or unreadable records are not an error: the public half still shows.
    let local = match load_local_export(&data_dir) {
        Ok(export) => export,
        Err(e) => {
            eprintln!("handdown models: {e}; local records skipped");
            handdown::stats::export(&[], &[], None, None)
        }
    };
    print!(
        "{}",
        handdown::stats::render_models(
            &local,
            hardware.gpu.as_deref(),
            hardware.vram_gb,
            handdown::stats::ModelsOptions { all, by_size },
        )
    );
    Ok(())
}

/// The grouped export of this computer's records, the same groups `stats --export` writes.
fn load_local_export(data_dir: &std::path::Path) -> anyhow::Result<handdown::stats::Export> {
    let (records, _) = handdown::stats::load(&handdown::stats::stats_path(data_dir))?;
    let (corrections, _) =
        handdown::stats::load_corrections(&handdown::stats::corrections_path(data_dir))?;
    Ok(handdown::stats::export(&records, &corrections, None, None))
}

/// Format Unix seconds as a UTC calendar date and time without adding a date dependency.
fn format_datetime(seconds: u64) -> String {
    let days = (seconds / 86_400) as i64;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    if month <= 2 {
        year += 1;
    }
    let within_day = seconds % 86_400;
    let hour = within_day / 3_600;
    let minute = (within_day % 3_600) / 60;
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}")
}

fn run_setup_from_main(path: Option<PathBuf>) -> anyhow::Result<()> {
    let path = match path {
        Some(path) => path,
        None => std::env::current_dir()?,
    };
    match setup::run_init_from_main(&path) {
        Ok(outcome) => {
            println!("{}", setup::render_outcome(&outcome, "init --from-main"));
            Ok(())
        }
        Err(e) => {
            eprintln!("handdown init --from-main: {e}");
            std::process::exit(1);
        }
    }
}

fn run_setup(
    init: bool,
    path: Option<PathBuf>,
    target: Option<String>,
    verify: Option<String>,
    force: bool,
    local: bool,
) -> anyhow::Result<()> {
    let targets = match target.as_deref() {
        Some(t) => setup::parse_targets(t).map_err(anyhow::Error::msg)?,
        None => ALL_TARGETS.to_vec(),
    };
    let opts = InitOptions {
        path: match path {
            Some(p) => p,
            None => std::env::current_dir()?,
        },
        targets,
        verify,
        force,
        local,
    };
    let (result, verb) = if init {
        (setup::run_init(&opts), "init")
    } else {
        (setup::run_uninit(&opts), "uninit")
    };
    match result {
        Ok(outcome) => {
            println!("{}", setup::render_outcome(&outcome, verb));
            Ok(())
        }
        Err(e) => {
            eprintln!("handdown {verb}: {e}");
            std::process::exit(1);
        }
    }
}

#[tokio::main]
async fn serve() -> anyhow::Result<()> {
    let config = Config::load()?;
    let data_dir = config::data_dir();
    let log_dir = data_dir.join("logs");
    std::fs::create_dir_all(&log_dir)?;
    init_tracing(&log_dir);

    let store = TaskStore::new(&data_dir)?;
    let llm = LlmClient::new(
        &config.llm,
        Duration::from_secs(config.limits.request_timeout_secs),
    );
    let codegraph = detect_command(&config.codegraph);
    tracing::info!(
        server = config.llm.server.as_str(),
        base_url = %config.llm.base_url,
        model = %config.llm.model,
        sends = %config.llm.sends_line(),
        codegraph = ?codegraph,
        "handdown starting"
    );
    let hardware = handdown::hardware::resolve(
        &config.hardware,
        &config.llm.base_url,
        handdown::hardware::detect,
    );
    let manager = TaskManager::new_with_hardware(
        Arc::new(llm.clone()),
        config,
        store,
        CodegraphPool::new(codegraph),
        log_dir,
        hardware,
    );
    let service = HanddownServer::new(manager, llm)
        .serve(rmcp::transport::stdio())
        .await?;
    service.waiting().await?;
    Ok(())
}

/// Logs go to stderr and `<data_dir>/logs/handdown.log`; stdout carries only MCP messages.
fn init_tracing(log_dir: &std::path::Path) {
    let filter = EnvFilter::try_from_env("HANDDOWN_LOG").unwrap_or_else(|_| EnvFilter::new("info"));
    let stderr = fmt::layer().with_writer(std::io::stderr).with_ansi(false);
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_dir.join("handdown.log"))
        .ok()
        .map(|f| fmt::layer().with_writer(Mutex::new(f)).with_ansi(false));
    let _ = tracing_subscriber::registry()
        .with(filter)
        .with(stderr)
        .with(file)
        .try_init();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hint_lists_config_and_nudges_only_without_a_config_file() {
        let without = terminal_hint(false);
        let with = terminal_hint(true);
        assert!(with.contains("handdown config"), "{with}");
        assert!(without.contains("No config file yet"), "{without}");
        assert!(!with.contains("No config file yet"), "{with}");
    }

    #[test]
    fn config_parses_ram_gb() {
        let cli = Cli::try_parse_from(["handdown", "config", "--ram-gb", "31"]).unwrap();
        match cli.command {
            Some(Command::Config { ram_gb, .. }) => assert_eq!(ram_gb, Some(31)),
            _ => panic!("expected config"),
        }
    }

    #[test]
    fn stats_mark_parses_the_new_flags() {
        let cli = Cli::try_parse_from([
            "handdown",
            "stats",
            "mark",
            "t1",
            "--shortfall-cause",
            "model_limit",
            "--delegate-again",
            "split",
        ])
        .unwrap();
        match cli.command {
            Some(Command::Stats {
                command:
                    Some(StatsCommand::Mark {
                        task_id,
                        shortfall_cause,
                        delegate_again,
                        ..
                    }),
                ..
            }) => {
                assert_eq!(task_id, "t1");
                assert_eq!(
                    shortfall_cause,
                    Some(handdown::stats::ShortfallCause::ModelLimit)
                );
                assert_eq!(delegate_again, Some(handdown::stats::DelegateAgain::Split));
            }
            _ => panic!("expected stats mark"),
        }
    }

    #[test]
    fn stats_mark_still_needs_one_field() {
        assert!(Cli::try_parse_from(["handdown", "stats", "mark", "t1"]).is_err());
    }
}
