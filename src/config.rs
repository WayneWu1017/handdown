//! Global and per-project configuration.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::server_kind::{BudgetField, ServerKind};

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Config {
    pub llm: LlmConfig,
    pub limits: Limits,
    pub codegraph: CodegraphConfig,
    pub web: WebConfig,
    /// GPU and VRAM for this computer, or for a remotely configured server.
    pub hardware: HardwareConfig,
}

/// `[hardware]`: empty string / 0 means that the field is unset.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct HardwareConfig {
    pub gpu: String,
    pub vram_gb: u32,
    /// System RAM of the server's computer in GiB; 0 = unknown.
    pub ram_gb: u32,
}

/// `[web]`: the local model's search tools. Global only, so a project cannot add a key or a site.
#[derive(Clone, Deserialize)]
#[serde(default)]
pub struct WebConfig {
    /// Empty = the tools are not offered.
    pub exa_api_key: String,
    /// Trusted sites (`host` or `host/path`); not set = the built-in list, empty = web off.
    pub sites: Option<Vec<String>>,
    /// The only address the web tools contact.
    pub base_url: String,
}

impl Default for WebConfig {
    fn default() -> Self {
        WebConfig {
            exa_api_key: String::new(),
            sites: None,
            base_url: "https://api.exa.ai".into(),
        }
    }
}

impl std::fmt::Debug for WebConfig {
    /// The key is only shown as set / not set.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let key = if self.exa_api_key.is_empty() {
            "not set"
        } else {
            "set"
        };
        f.debug_struct("WebConfig")
            .field("exa_api_key", &key)
            .field("sites", &self.sites)
            .field("base_url", &self.base_url)
            .finish()
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct LlmConfig {
    pub base_url: String,
    pub model: String,
    pub api_key: String,
    /// Sent as `reasoning_effort` on every chat request; "" = do not send it.
    pub reasoning_effort: String,
    /// Per-turn cap on thinking tokens, sent as `thinking_budget` only together with a
    /// `low` or `medium` effort (a cap on high effort cuts its reasoning mid-way and
    /// hurts quality). 0 = never send it.
    pub thinking_budget: u32,
    /// Which kind of server this is; decides the default address and which fields to send.
    pub server: ServerKind,
    /// Overrides the server kind's table: send `reasoning_effort` (true) or never (false).
    pub send_reasoning_effort: Option<bool>,
    /// Same for `thinking_budget`.
    pub send_thinking_budget: Option<bool>,
    /// Overrides the server kind's table: allow `delegate_task` to name another model (true) or never (false).
    pub model_switch: Option<bool>,
    /// The model's context window in tokens; 0 = ask the server.
    pub context_length: u64,
}

impl LlmConfig {
    /// Whether this server gets `reasoning_effort` (the override, else the kind's table).
    pub fn sends_reasoning_effort(&self) -> bool {
        self.send_reasoning_effort
            .unwrap_or(self.server.caps().reasoning_effort)
    }

    pub fn sends_thinking_budget(&self) -> bool {
        self.send_thinking_budget
            .unwrap_or(self.server.caps().thinking_budget)
    }

    /// Whether a task may name a model other than `model` (the override, else the kind's table).
    pub fn switches_models(&self) -> bool {
        self.model_switch.unwrap_or(self.server.caps().model_switch)
    }

    /// One line for `config --show` and `handdown_status`.
    pub fn sends_line(&self) -> String {
        let yes_no = |b: bool| if b { "yes" } else { "no" };
        let key = self.server.caps().budget_field;
        let budget = match (self.sends_thinking_budget(), key) {
            (true, BudgetField::ReasoningBudgetTokens) => {
                format!("yes ({})", key.key())
            }
            (sends, _) => yes_no(sends).to_string(),
        };
        format!(
            "sends: reasoning_effort={}, thinking_budget={budget}, model switching={}",
            yes_no(self.sends_reasoning_effort()),
            yes_no(self.switches_models())
        )
    }

    /// One line for `handdown_status`: can tasks pick the model, and why.
    pub fn switching_line(&self) -> String {
        let source = if self.model_switch.is_some() {
            "config override"
        } else {
            "server type table"
        };
        format!(
            "model switching: {} ({source})",
            if self.switches_models() { "yes" } else { "no" }
        )
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Limits {
    /// Counts tool calls, not model turns; `max_tool_rounds` is the old name.
    #[serde(alias = "max_tool_rounds")]
    pub max_tool_calls: u32,
    pub max_verify_attempts: u32,
    /// How many times one task may call `run_check`.
    pub max_check_calls: u32,
    /// How many times one task may call `run_command` (counted apart from `run_check`).
    pub max_command_calls: u32,
    /// How often one task may pause to ask the cloud agent with `ask_cloud`; 0 = never.
    pub max_questions: u32,
    /// Searches one run may send with `web_search`; 0 = the tool is not offered.
    pub max_web_searches: u32,
    /// Pages one run may read with `web_fetch`; 0 = the tool is not offered.
    pub max_web_fetches: u32,
    /// Timeout of one `run_check` (also capped by the time the task has left).
    pub check_timeout_secs: u64,
    /// Timeout of the final verify after `finish` (also capped by the time the task has left). Without its own
    /// limit a verify that hangs would hold the task until `task_timeout_secs` ran out.
    pub verify_timeout_secs: u64,
    pub task_timeout_secs: u64,
    pub request_timeout_secs: u64,
}

/// `command`: "" = auto-detect, "off" = disabled, otherwise an explicit path.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct CodegraphConfig {
    pub command: String,
}

impl Default for LlmConfig {
    fn default() -> Self {
        LlmConfig {
            base_url: "http://127.0.0.1:47831/v1".into(),
            model: "iq3_s".into(),
            api_key: String::new(),
            reasoning_effort: "medium".into(),
            thinking_budget: 4096,
            server: ServerKind::Strata,
            send_reasoning_effort: None,
            send_thinking_budget: None,
            model_switch: None,
            context_length: 0,
        }
    }
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            max_tool_calls: 160,
            max_verify_attempts: 3,
            max_check_calls: 6,
            max_command_calls: 12,
            max_questions: 1,
            max_web_searches: 5,
            max_web_fetches: 5,
            check_timeout_secs: 300,
            verify_timeout_secs: 600,
            task_timeout_secs: 3600,
            request_timeout_secs: 600,
        }
    }
}

impl Config {
    /// Load from [`config_path`]; missing file means defaults.
    pub fn load() -> anyhow::Result<Config> {
        Self::load_from(&config_path())
    }

    pub fn load_from(path: &Path) -> anyhow::Result<Config> {
        read_toml_or_default(path)
    }
}

/// Per-project settings from `<project_root>/.handdown.toml`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ProjectConfig {
    pub verify: Option<String>,
    /// Quick build / type check behind the model's `run_check` tool; falls back to `verify`.
    pub check: Option<String>,
    /// Extra environment for the verify command; `${NAME}` expands from handdown's own env.
    pub env: BTreeMap<String, String>,
    /// `false` = no web tools for tasks in this project.
    pub web: Option<bool>,
    /// Command that captures screenshots; blank or unset means no screenshots.
    pub screenshot: Option<String>,
    /// `false` = no named commands for tasks in this project; a table overrides or
    /// removes single command names.
    pub commands: CommandsConfig,
    /// Gitignore-style patterns for acceptance tests the local model may not change.
    pub protected_tests: Vec<String>,
}

/// `[commands]`: `false` turns named commands off, a table replaces single names.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum CommandsConfig {
    Enabled(bool),
    Table(BTreeMap<String, CommandEntry>),
}

impl Default for CommandsConfig {
    fn default() -> Self {
        CommandsConfig::Enabled(true)
    }
}

/// One `[commands.<name>]` entry: a bare string, or a table with an optional `filter`
/// template that must contain `{filter}`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum CommandEntry {
    Run(String),
    Full(CommandEntryFull),
}

/// `{ run = "…", filter = "… with {filter} …" }`; an unknown key is an error.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommandEntryFull {
    pub run: String,
    #[serde(default)]
    pub filter: Option<String>,
}

impl ProjectConfig {
    pub fn load(project_root: &Path) -> anyhow::Result<ProjectConfig> {
        let path = project_root.join(".handdown.toml");
        let mut cfg: ProjectConfig = read_toml_or_default(&path)?;
        cfg.check_commands()?;
        cfg.protected_tests = cfg
            .protected_tests
            .iter()
            .filter_map(|pattern| {
                crate::sandbox::normalize_protected_test_pattern(pattern)
                    .map(|normalized| (pattern.clone(), normalized))
            })
            .map(|(original, normalized)| {
                if normalized.contains('\\')
                    || normalized.as_bytes().get(1) == Some(&b':')
                {
                    anyhow::bail!(
                        "protected_tests pattern '{original}' must use '/' and be relative to the project root"
                    );
                }
                let mut builder = ignore::gitignore::GitignoreBuilder::new("");
                // Validate with the same glob parser, but require a complete pattern here.
                builder.allow_unclosed_class(false);
                builder
                    .add_line(None, &normalized)
                    .map_err(|e| {
                        anyhow::anyhow!("protected_tests pattern '{original}': {e}")
                    })?;
                Ok(normalized)
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        Ok(cfg)
    }

    /// Every `filter` template must contain `{filter}`.
    fn check_commands(&self) -> anyhow::Result<()> {
        if let CommandsConfig::Table(table) = &self.commands {
            for (name, entry) in table {
                if let CommandEntry::Full(CommandEntryFull {
                    filter: Some(filter),
                    ..
                }) = entry
                    && !filter.contains("{filter}")
                {
                    anyhow::bail!("commands.{name}: filter must contain {{filter}}: {filter}");
                }
            }
        }
        Ok(())
    }
}

fn read_toml_or_default<T: Default + serde::de::DeserializeOwned>(
    path: &Path,
) -> anyhow::Result<T> {
    match std::fs::read_to_string(path) {
        Ok(text) => toml::from_str(&text)
            .map_err(|e| anyhow::anyhow!("invalid config {}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(anyhow::anyhow!("cannot read {}: {e}", path.display())),
    }
}

fn project_dirs() -> Option<directories::ProjectDirs> {
    directories::ProjectDirs::from("", "", "handdown")
}

/// Global config file. `HANDDOWN_CONFIG` overrides the platform default.
pub fn config_path() -> PathBuf {
    if let Some(p) = std::env::var_os("HANDDOWN_CONFIG") {
        return PathBuf::from(p);
    }
    project_dirs()
        .map(|d| d.config_dir().join("config.toml"))
        .unwrap_or_else(|| PathBuf::from("handdown.toml"))
}

/// Root for task state and logs. `HANDDOWN_DATA_DIR` overrides the platform default.
pub fn data_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("HANDDOWN_DATA_DIR") {
        return PathBuf::from(p);
    }
    project_dirs()
        .map(|d| d.data_local_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from(".handdown"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn web_defaults_have_no_key_and_five_of_each() {
        let c = Config::default();
        assert_eq!(c.web.exa_api_key, "");
        assert_eq!(c.web.sites, None);
        assert_eq!(c.web.base_url, "https://api.exa.ai");
        assert_eq!(c.limits.max_web_searches, 5);
        assert_eq!(c.limits.max_web_fetches, 5);
        assert_eq!(ProjectConfig::default().web, None);
    }

    #[test]
    fn web_settings_are_read_and_the_key_is_never_printed() {
        let c: Config =
            toml::from_str("[web]\nexa_api_key = \"k-secret\"\nsites = [\"docs.rs\"]\n").unwrap();
        assert_eq!(c.web.exa_api_key, "k-secret");
        assert_eq!(c.web.sites, Some(vec!["docs.rs".to_string()]));
        let shown = format!("{c:?}");
        assert!(!shown.contains("k-secret"), "{shown}");
        let p: ProjectConfig = toml::from_str("web = false").unwrap();
        assert_eq!(p.web, Some(false));
    }

    #[test]
    fn defaults_when_file_missing() {
        let dir = tempfile::tempdir().unwrap();
        let c = Config::load_from(&dir.path().join("nope.toml")).unwrap();
        assert_eq!(c.llm.base_url, "http://127.0.0.1:47831/v1");
        assert_eq!(c.llm.model, "iq3_s");
        assert_eq!(c.llm.api_key, "");
        assert_eq!(c.limits.max_tool_calls, 160);
        assert_eq!(c.limits.max_verify_attempts, 3);
        assert_eq!(c.limits.task_timeout_secs, 3600);
        assert_eq!(c.limits.request_timeout_secs, 600);
        assert_eq!(c.codegraph.command, "");
        assert_eq!(c.hardware.gpu, "");
        assert_eq!(c.hardware.vram_gb, 0);
        assert_eq!(c.hardware.ram_gb, 0);
        assert_eq!(c.llm.reasoning_effort, "medium");
    }

    fn load_llm(body: &str) -> anyhow::Result<LlmConfig> {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("config.toml");
        std::fs::write(&p, body).unwrap();
        Config::load_from(&p).map(|c| c.llm)
    }

    #[test]
    fn server_defaults_to_strata() {
        let dir = tempfile::tempdir().unwrap();
        let missing = Config::load_from(&dir.path().join("nope.toml"))
            .unwrap()
            .llm;
        for llm in [missing, load_llm("[llm]\nmodel = \"x\"\n").unwrap()] {
            assert_eq!(llm.server, ServerKind::Strata);
            assert_eq!(llm.send_reasoning_effort, None);
            assert_eq!(llm.send_thinking_budget, None);
            assert!(llm.sends_reasoning_effort());
            assert!(llm.sends_thinking_budget());
        }
    }

    #[test]
    fn server_ollama_sends_nothing_by_default() {
        let llm = load_llm("[llm]\nserver = \"ollama\"\n").unwrap();
        assert!(!llm.sends_reasoning_effort());
        assert!(!llm.sends_thinking_budget());
        assert_eq!(
            llm.sends_line(),
            "sends: reasoning_effort=no, thinking_budget=no, model switching=no"
        );
        assert_eq!(
            LlmConfig::default().sends_line(),
            "sends: reasoning_effort=yes, thinking_budget=yes, model switching=no"
        );
        let basalt = load_llm("[llm]\nserver = \"basalt\"\n").unwrap();
        assert_eq!(
            basalt.sends_line(),
            "sends: reasoning_effort=yes, thinking_budget=yes (reasoning_budget_tokens), model switching=yes"
        );
    }

    #[test]
    fn model_switch_defaults_from_the_table() {
        assert!(!LlmConfig::default().switches_models());
        let basalt = load_llm("[llm]\nserver = \"basalt\"\n").unwrap();
        assert!(basalt.switches_models());
        assert_eq!(basalt.model_switch, None);
    }

    #[test]
    fn model_switch_override_wins_both_ways() {
        let off = load_llm("[llm]\nserver = \"basalt\"\nmodel_switch = false\n").unwrap();
        assert!(!off.switches_models());
        let on = load_llm("[llm]\nmodel_switch = true\n").unwrap();
        assert!(on.switches_models());
    }

    #[test]
    fn switching_line_names_its_source() {
        let table = load_llm("[llm]\nserver = \"basalt\"\n").unwrap();
        assert_eq!(
            table.switching_line(),
            "model switching: yes (server type table)"
        );
        let over = load_llm("[llm]\nmodel_switch = true\n").unwrap();
        assert_eq!(
            over.switching_line(),
            "model switching: yes (config override)"
        );
        assert_eq!(
            LlmConfig::default().switching_line(),
            "model switching: no (server type table)"
        );
    }

    #[test]
    fn overrides_win_both_ways() {
        let on = load_llm("[llm]\nserver = \"ollama\"\nsend_reasoning_effort = true\n").unwrap();
        assert!(on.sends_reasoning_effort());
        assert!(!on.sends_thinking_budget());
        let off = load_llm("[llm]\nsend_thinking_budget = false\n").unwrap();
        assert!(off.sends_reasoning_effort());
        assert!(!off.sends_thinking_budget());
    }

    #[test]
    fn unknown_server_is_an_error_naming_file_and_values() {
        let err = load_llm("[llm]\nserver = \"nope\"\n")
            .unwrap_err()
            .to_string();
        assert!(err.contains("config.toml"), "{err}");
        assert!(err.contains("llamacpp"), "{err}");
    }

    #[test]
    fn old_max_tool_rounds_key_still_works() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("config.toml");
        std::fs::write(&p, "[limits]\nmax_tool_rounds = 12\n").unwrap();
        assert_eq!(Config::load_from(&p).unwrap().limits.max_tool_calls, 12);
    }

    #[test]
    fn thinking_budget_defaults_to_4096() {
        let dir = tempfile::tempdir().unwrap();
        let c = Config::load_from(&dir.path().join("nope.toml")).unwrap();
        assert_eq!(c.llm.thinking_budget, 4096);
    }

    #[test]
    fn thinking_budget_zero_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("config.toml");
        std::fs::write(
            &p,
            "[llm]
thinking_budget = 0\n",
        )
        .unwrap();
        assert_eq!(Config::load_from(&p).unwrap().llm.thinking_budget, 0);
    }

    #[test]
    fn empty_reasoning_effort_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("config.toml");
        std::fs::write(&p, "[llm]\nreasoning_effort = \"\"\n").unwrap();
        assert_eq!(Config::load_from(&p).unwrap().llm.reasoning_effort, "");
    }

    #[test]
    fn project_config_reads_env() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join(".handdown.toml"),
            "verify = \"x\"\n[env]\nPATH = \"C:\\\\bin;${PATH}\"\n",
        )
        .unwrap();
        let p = ProjectConfig::load(dir.path()).unwrap();
        assert_eq!(p.env["PATH"], "C:\\bin;${PATH}");
    }

    #[test]
    fn hardware_is_read_from_its_own_section() {
        let c: Config =
            toml::from_str("[hardware]\ngpu = \"RTX 5060 Ti\"\nvram_gb = 16\n").unwrap();
        assert_eq!(c.hardware.gpu, "RTX 5060 Ti");
        assert_eq!(c.hardware.vram_gb, 16);
        let empty: Config = toml::from_str("[hardware]\ngpu = \"\"\nvram_gb = 0\n").unwrap();
        assert_eq!(empty.hardware.gpu, "");
        assert_eq!(empty.hardware.vram_gb, 0);
    }

    #[test]
    fn partial_file_overrides_only_given_fields() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("config.toml");
        std::fs::write(&p, "[llm]\nmodel = \"x\"\n").unwrap();
        let c = Config::load_from(&p).unwrap();
        assert_eq!(c.llm.model, "x");
        assert_eq!(c.llm.base_url, "http://127.0.0.1:47831/v1");
        assert_eq!(c.limits.max_tool_calls, 160);
    }

    #[test]
    fn check_and_limits_defaults() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(ProjectConfig::load(dir.path()).unwrap().check, None);
        let c = Config::load_from(&dir.path().join("none.toml")).unwrap();
        assert_eq!(c.limits.max_check_calls, 6);
        assert_eq!(c.limits.max_command_calls, 12);
        assert_eq!(c.limits.check_timeout_secs, 300);
        assert_eq!(c.limits.verify_timeout_secs, 600);
        assert_eq!(c.limits.max_questions, 1);
    }

    #[test]
    fn commands_default_to_enabled() {
        let dir = tempfile::tempdir().unwrap();
        assert!(matches!(
            ProjectConfig::load(dir.path()).unwrap().commands,
            CommandsConfig::Enabled(true)
        ));
        let p: ProjectConfig = toml::from_str("commands = false\n").unwrap();
        assert!(matches!(p.commands, CommandsConfig::Enabled(false)));
    }

    #[test]
    fn commands_table_reads_run_and_filter() {
        let p: ProjectConfig = toml::from_str(
            "[commands]\ntest = \"cargo test --workspace\"\n\n[commands.lint]\nrun = \"cargo clippy\"\nfilter = \"cargo clippy {filter}\"\n",
        )
        .unwrap();
        match p.commands {
            CommandsConfig::Table(t) => {
                assert_eq!(
                    t["test"],
                    CommandEntry::Run("cargo test --workspace".into())
                );
                match &t["lint"] {
                    CommandEntry::Full(CommandEntryFull { run, filter }) => {
                        assert_eq!(run, "cargo clippy");
                        assert_eq!(filter.as_deref(), Some("cargo clippy {filter}"));
                    }
                    other => panic!("{other:?}"),
                }
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn commands_filter_without_placeholder_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join(".handdown.toml"),
            "[commands.test]\nrun = \"cargo test\"\nfilter = \"--exact\"\n",
        )
        .unwrap();
        let err = ProjectConfig::load(dir.path()).unwrap_err().to_string();
        assert!(err.contains("test"), "{err}");
        assert!(err.contains("{filter}"), "{err}");
    }

    #[test]
    fn commands_unknown_key_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join(".handdown.toml"),
            "[commands.test]\nrun = \"cargo test\"\nextra = 1\n",
        )
        .unwrap();
        // An untagged enum cannot name the offending key; the load must fail.
        assert!(ProjectConfig::load(dir.path()).is_err());
    }

    #[test]
    fn project_config_reads_check() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join(".handdown.toml"),
            "check = \"cargo check\"
",
        )
        .unwrap();
        let p = ProjectConfig::load(dir.path()).unwrap();
        assert_eq!(p.check.as_deref(), Some("cargo check"));
    }

    #[test]
    fn partial_limits_keep_check_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("config.toml");
        std::fs::write(
            &p,
            "[limits]
max_tool_calls = 10
max_questions = 0
",
        )
        .unwrap();
        let c = Config::load_from(&p).unwrap();
        assert_eq!(c.limits.max_tool_calls, 10);
        assert_eq!(c.limits.max_questions, 0);
        assert_eq!(c.limits.max_check_calls, 6);
        assert_eq!(c.limits.check_timeout_secs, 300);
    }

    #[test]
    fn protected_tests_are_normalized_and_validated() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join(".handdown.toml"),
            "protected_tests = [\"  \", \"./tests/\", \"tests/api.rs\", \"*.golden\"]\n",
        )
        .unwrap();
        assert_eq!(
            ProjectConfig::load(dir.path()).unwrap().protected_tests,
            ["tests/", "tests/api.rs", "*.golden"]
        );
        for pattern in ["tests\\api.rs", "C:/tests/api.rs", "tests/{api.rs"] {
            std::fs::write(
                dir.path().join(".handdown.toml"),
                format!("protected_tests = [{pattern:?}]\n"),
            )
            .unwrap();
            let error = ProjectConfig::load(dir.path()).unwrap_err().to_string();
            assert!(error.contains("protected_tests"), "{error}");
            assert!(error.contains(pattern), "{error}");
        }
    }

    #[test]
    fn project_config_reads_verify() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(ProjectConfig::load(dir.path()).unwrap().verify, None);
        std::fs::write(
            dir.path().join(".handdown.toml"),
            "verify = \"cargo check\"\n",
        )
        .unwrap();
        assert_eq!(
            ProjectConfig::load(dir.path()).unwrap().verify.as_deref(),
            Some("cargo check")
        );
    }
}
