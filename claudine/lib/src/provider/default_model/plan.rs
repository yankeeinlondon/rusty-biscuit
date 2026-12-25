//! Which files each provider reads its default model from, in order.
//!
//! A plan is decided from the context alone, before anything is read: the
//! candidates in precedence order (the first that names a model wins), plus a
//! finding for each path variable whose value cannot be used. Planning reads
//! no file, so a test can check every platform's paths from any host.
//!
//! The order and paths are the configuration audit's matrix, one
//! [`DefaultModelSpec`] per provider in [`specs`].

use std::path::{Path, PathBuf};

use super::{ConfigPlatform, DefaultModelContext, DefaultModelSource, MAX_ANCESTOR_DEPTH, UnreadableConfigKind};

/// One provider's default-model configuration: what it reads and how.
///
/// Reached through
/// [`ProviderBehavior::default_model_spec`](crate::provider::ProviderBehavior::default_model_spec).
#[derive(Debug)]
pub struct DefaultModelSpec {
    /// Every environment variable [`Self::plan`] reads. A lookup's cache key
    /// holds their values, so a variable missing here would serve one
    /// environment's answer to another.
    pub(super) variables: &'static [&'static str],
    /// Whether any candidate depends on the working directory or repository.
    pub(super) project_scoped: bool,
    /// The provider switch that makes a launch ignore project-local files.
    pub(super) project_config_off: Option<&'static str>,
    pub(super) extract: Extract,
    plan: fn(&mut Planner<'_, '_>),
}

/// How a parsed candidate names its model.
#[derive(Debug, Clone, Copy)]
pub(super) enum Extract {
    /// The first of these key paths holding text names the model.
    Paths(&'static [&'static [&'static str]]),
    /// Pi's settings: `defaultModel` and `defaultProvider` are each taken from
    /// the first candidate that sets them, and combine as `provider/model`.
    PiMerge,
}

/// A candidate's text format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Format {
    Json,
    /// JSON with comments and trailing commas (`.jsonc`).
    Jsonc,
    Toml,
    Yaml,
}

impl Format {
    /// `.jsonc` is JSON with comments; any other name is strict JSON.
    fn json_by_name(name: &str) -> Self {
        if name.ends_with(".jsonc") { Self::Jsonc } else { Self::Json }
    }
}

/// One configuration that may name the model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Candidate<'a> {
    pub(super) source: DefaultModelSource,
    pub(super) format: Format,
    /// The text of an inline configuration variable; `None` for a file.
    pub(super) inline: Option<&'a str>,
}

/// A provider's candidates and the path variables it could not use.
#[derive(Debug, Default)]
pub(super) struct Planned<'a> {
    pub(super) candidates: Vec<Candidate<'a>>,
    pub(super) issues: Vec<(DefaultModelSource, UnreadableConfigKind, String)>,
    /// Every variable the plan read, so a test can hold it to
    /// [`DefaultModelSpec::variables`].
    #[cfg(test)]
    pub(super) read: Vec<&'static str>,
}

pub(super) fn plan<'a>(spec: &DefaultModelSpec, ctx: &DefaultModelContext<'a>) -> Planned<'a> {
    let mut planner = Planner { ctx, planned: Planned::default() };
    (spec.plan)(&mut planner);
    planner.planned
}

/// A path variable's value.
enum PathVar {
    Unset,
    /// Unusable for the platform; already recorded as an issue.
    Invalid,
    Valid(PathBuf),
}

/// Builds one plan. Every variable is read through it, so that the planned
/// candidates and the cache key see the same normalized lookup.
pub(super) struct Planner<'c, 'a> {
    ctx: &'c DefaultModelContext<'a>,
    planned: Planned<'a>,
}

impl<'a> Planner<'_, 'a> {
    fn platform(&self) -> ConfigPlatform {
        self.ctx.platform
    }

    /// A variable's authored value, bounded before trimming or splitting it.
    fn var(&mut self, name: &'static str) -> Result<Option<&'a str>, ()> {
        #[cfg(test)]
        self.planned.read.push(name);
        let value = self.ctx.var(name);
        if value.is_some_and(|text| text.len() as u64 > super::MAX_CONFIG_FILE_BYTES) {
            let (kind, reason) = super::read::too_large();
            self.planned.issues.push((DefaultModelSource::Env(name), kind, reason));
            return Err(());
        }
        Ok(value)
    }

    fn path_var(&mut self, name: &'static str) -> PathVar {
        match self.var(name).map(|value| value.map(str::trim)) {
            Ok(None) => PathVar::Unset,
            Ok(Some(value)) if self.platform().is_absolute(value) => PathVar::Valid(PathBuf::from(value)),
            Ok(Some(_)) => {
                self.invalid(name);
                PathVar::Invalid
            }
            Err(()) => PathVar::Invalid,
        }
    }

    fn invalid(&mut self, name: &'static str) {
        self.planned.issues.push((
            DefaultModelSource::Env(name),
            UnreadableConfigKind::InvalidPath,
            "the value is not an absolute path, so it names no file".to_string(),
        ));
    }

    /// The directory a variable names, else `fallback` under the home.
    fn dir_or_home(&mut self, name: &'static str, fallback: &[&str]) -> Option<PathBuf> {
        match self.path_var(name) {
            PathVar::Valid(dir) => Some(dir),
            PathVar::Unset | PathVar::Invalid => self.home(fallback),
        }
    }

    fn home(&self, parts: &[&str]) -> Option<PathBuf> {
        self.ctx.home.map(|home| join(home, parts))
    }

    fn file(&mut self, path: PathBuf, format: Format) {
        self.planned.candidates.push(Candidate { source: DefaultModelSource::File(path), format, inline: None });
    }

    fn files(&mut self, dir: &Path, names: &[&str]) {
        for name in names {
            self.file(dir.join(name), Format::json_by_name(name));
        }
    }

    fn inline(&mut self, name: &'static str) {
        if let Ok(Some(text)) = self.var(name) && !text.trim().is_empty() {
            self.planned.candidates.push(Candidate {
                source: DefaultModelSource::Env(name),
                format: Format::Json,
                inline: Some(text),
            });
        }
    }

    /// The machine-wide directory an application's administrators manage:
    /// `/Library/Application Support/<mac>`, `/etc/<linux>`, or
    /// `%ProgramData%\<windows>` (none when `ProgramData` is not usable).
    fn system_dir(&mut self, mac: &str, linux: &str, windows: &str) -> Option<PathBuf> {
        match self.platform() {
            ConfigPlatform::MacOs => Some(machine(&["Library", "Application Support", mac])),
            ConfigPlatform::Linux => Some(machine(&["etc", linux])),
            ConfigPlatform::Windows => match self.path_var("PROGRAMDATA") {
                PathVar::Valid(dir) => Some(dir.join(windows)),
                PathVar::Unset | PathVar::Invalid => None,
            },
        }
    }

    /// `$XDG_CONFIG_HOME`, else `<home>/.config`, on every platform.
    fn xdg_config(&mut self) -> Option<PathBuf> {
        match self.path_var("XDG_CONFIG_HOME") {
            PathVar::Valid(dir) => Some(dir),
            PathVar::Unset | PathVar::Invalid => self.home(&[".config"]),
        }
    }

    /// The one project directory of a provider that does not search upward:
    /// the repository root, else the working directory.
    fn project_root(&self) -> Option<PathBuf> {
        if !self.ctx.include_project_config {
            return None;
        }
        self.ctx.repo_root.or(self.ctx.cwd).map(Path::to_path_buf)
    }

    /// The directories of a provider that searches upward, nearest first:
    /// from the working directory up to the repository root inclusive, at
    /// most [`MAX_ANCESTOR_DEPTH`] of them. The comparison is lexical; a
    /// repository root that does not contain the working directory, or an
    /// unknown one, limits the search to the working directory.
    fn project_walk(&self) -> Vec<PathBuf> {
        if !self.ctx.include_project_config {
            return Vec::new();
        }
        let Some(cwd) = self.ctx.cwd else {
            return self.ctx.repo_root.map(Path::to_path_buf).into_iter().collect();
        };
        match self.ctx.repo_root.filter(|root| cwd.starts_with(root)) {
            Some(root) => cwd
                .ancestors()
                .take(MAX_ANCESTOR_DEPTH)
                .take_while(|dir| dir.starts_with(root))
                .map(Path::to_path_buf)
                .collect(),
            None => vec![cwd.to_path_buf()],
        }
    }
}

/// A fixed machine-wide Unix path, `/` followed by `parts`.
///
/// A test that reads files rebases these onto its own directory
/// (`tests::with_machine_root`), so the host's real `/etc` never answers.
fn machine(parts: &[&str]) -> PathBuf {
    #[cfg(test)]
    if let Some(root) = MACHINE_ROOT.with(|root| root.borrow().clone()) {
        return join(&root, parts);
    }
    join(Path::new("/"), parts)
}

#[cfg(test)]
thread_local! {
    pub(super) static MACHINE_ROOT: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// `base` joined one component at a time, so each separator is the host's.
fn join(base: &Path, parts: &[&str]) -> PathBuf {
    parts.iter().fold(base.to_path_buf(), |path, part| path.join(part))
}

/// The ten providers' specifications.
pub(crate) mod specs {
    use super::*;

    pub(crate) static CLAUDE: DefaultModelSpec = DefaultModelSpec {
        variables: &["CLAUDE_CONFIG_DIR", "PROGRAMDATA"],
        project_scoped: true,
        project_config_off: None,
        // A persisted `env.ANTHROPIC_MODEL` wins over `model` in the same file.
        extract: Extract::Paths(&[&["env", "ANTHROPIC_MODEL"], &["model"]]),
        plan: claude,
    };

    fn claude(p: &mut Planner<'_, '_>) {
        if let Some(dir) = p.system_dir("ClaudeCode", "claude-code", "ClaudeCode") {
            p.file(dir.join("managed-settings.json"), Format::Json);
        }
        if let Some(root) = p.project_root() {
            let dir = root.join(".claude");
            p.file(dir.join("settings.local.json"), Format::Json);
            p.file(dir.join("settings.json"), Format::Json);
        }
        if let Some(dir) = p.dir_or_home("CLAUDE_CONFIG_DIR", &[".claude"]) {
            p.file(dir.join("settings.json"), Format::Json);
        }
    }

    /// Codex reads a project `.codex/config.toml` only for a project the user
    /// trusts; prediction reads it regardless, since Claudine runs in the
    /// developer's own workspace.
    pub(crate) static CODEX: DefaultModelSpec = DefaultModelSpec {
        variables: &["CODEX_HOME"],
        project_scoped: true,
        project_config_off: None,
        extract: Extract::Paths(&[&["model"]]),
        plan: codex,
    };

    fn codex(p: &mut Planner<'_, '_>) {
        for dir in p.project_walk() {
            p.file(join(&dir, &[".codex", "config.toml"]), Format::Toml);
        }
        if let Some(dir) = p.dir_or_home("CODEX_HOME", &[".codex"]) {
            p.file(dir.join("config.toml"), Format::Toml);
        }
        if p.platform() != ConfigPlatform::Windows {
            p.file(machine(&["etc", "codex", "config.toml"]), Format::Toml);
        }
    }

    pub(crate) static GEMINI: DefaultModelSpec = DefaultModelSpec {
        variables: &[
            "GEMINI_CLI_SYSTEM_SETTINGS_PATH",
            "PROGRAMDATA",
            "GEMINI_CLI_HOME",
            "GEMINI_CLI_SYSTEM_DEFAULTS_PATH",
        ],
        project_scoped: true,
        project_config_off: None,
        extract: Extract::Paths(&[&["model", "name"]]),
        plan: gemini,
    };

    fn gemini(p: &mut Planner<'_, '_>) {
        settings_layers(
            p,
            SettingsLayers {
                settings_var: "GEMINI_CLI_SYSTEM_SETTINGS_PATH",
                defaults_var: "GEMINI_CLI_SYSTEM_DEFAULTS_PATH",
                system: ("GeminiCli", "gemini-cli", "gemini-cli"),
                project_dir: ".gemini",
                user_var: "GEMINI_CLI_HOME",
                // The variable names the parent of `.gemini`.
                user_child: Some(".gemini"),
                user_home: &[".gemini"],
            },
        );
    }

    pub(crate) static QWEN: DefaultModelSpec = DefaultModelSpec {
        variables: &[
            "QWEN_CODE_SYSTEM_SETTINGS_PATH",
            "PROGRAMDATA",
            "QWEN_HOME",
            "QWEN_CODE_SYSTEM_DEFAULTS_PATH",
        ],
        project_scoped: true,
        project_config_off: None,
        extract: Extract::Paths(&[&["model", "name"]]),
        plan: qwen,
    };

    fn qwen(p: &mut Planner<'_, '_>) {
        settings_layers(
            p,
            SettingsLayers {
                settings_var: "QWEN_CODE_SYSTEM_SETTINGS_PATH",
                defaults_var: "QWEN_CODE_SYSTEM_DEFAULTS_PATH",
                system: ("QwenCode", "qwen-code", "qwen-code"),
                project_dir: ".qwen",
                user_var: "QWEN_HOME",
                user_child: None,
                user_home: &[".qwen"],
            },
        );
    }

    /// The four `settings.json` layers Gemini CLI and its Qwen Code fork share.
    struct SettingsLayers {
        settings_var: &'static str,
        defaults_var: &'static str,
        system: (&'static str, &'static str, &'static str),
        project_dir: &'static str,
        user_var: &'static str,
        user_child: Option<&'static str>,
        user_home: &'static [&'static str],
    }

    fn settings_layers(p: &mut Planner<'_, '_>, layers: SettingsLayers) {
        let (mac, linux, windows) = layers.system;
        let settings = p.path_var(layers.settings_var);
        let system = p.system_dir(mac, linux, windows);
        match settings {
            PathVar::Valid(file) => p.file(file, Format::Json),
            PathVar::Unset | PathVar::Invalid => {
                if let Some(dir) = &system {
                    p.file(dir.join("settings.json"), Format::Json);
                }
            }
        }
        if let Some(root) = p.project_root() {
            p.file(join(&root, &[layers.project_dir, "settings.json"]), Format::Json);
        }
        let user = match p.path_var(layers.user_var) {
            PathVar::Valid(dir) => Some(match layers.user_child {
                Some(child) => dir.join(child),
                None => dir,
            }),
            PathVar::Unset | PathVar::Invalid => p.home(layers.user_home),
        };
        if let Some(dir) = user {
            p.file(dir.join("settings.json"), Format::Json);
        }
        match p.path_var(layers.defaults_var) {
            PathVar::Valid(file) => p.file(file, Format::Json),
            PathVar::Unset | PathVar::Invalid => {
                if let Some(dir) = &system {
                    p.file(dir.join("system-defaults.json"), Format::Json);
                }
            }
        }
    }

    /// Goose reads XDG paths on every platform; older builds used the OS
    /// convention, kept as a fallback.
    pub(crate) static GOOSE: DefaultModelSpec = DefaultModelSpec {
        variables: &["GOOSE_PATH_ROOT", "XDG_CONFIG_HOME", "APPDATA", "GOOSE_ADDITIONAL_CONFIG_FILES", "PROGRAMDATA"],
        project_scoped: false,
        project_config_off: None,
        extract: Extract::Paths(&[&["GOOSE_MODEL"]]),
        plan: goose,
    };

    fn goose(p: &mut Planner<'_, '_>) {
        // A usable root replaces every other location.
        if let PathVar::Valid(root) = p.path_var("GOOSE_PATH_ROOT") {
            p.file(join(&root, &["config", "config.yaml"]), Format::Yaml);
            return;
        }
        if let Some(dir) = p.xdg_config() {
            p.file(join(&dir, &["goose", "config.yaml"]), Format::Yaml);
        }
        let legacy = match p.platform() {
            ConfigPlatform::Windows => match p.path_var("APPDATA") {
                PathVar::Valid(dir) => Some(dir),
                PathVar::Unset | PathVar::Invalid => None,
            },
            ConfigPlatform::MacOs => p.home(&["Library", "Application Support"]),
            ConfigPlatform::Linux => None,
        };
        if let Some(dir) = legacy {
            p.file(join(&dir, &["Block", "goose", "config", "config.yaml"]), Format::Yaml);
        }
        if let Ok(Some(list)) = p.var("GOOSE_ADDITIONAL_CONFIG_FILES") {
            let separator = p.platform().list_separator();
            let entries: Vec<&str> = list.split(separator).map(str::trim).filter(|entry| !entry.is_empty()).collect();
            // A later entry overrides an earlier one.
            let mut invalid = false;
            for entry in entries.into_iter().rev() {
                if p.platform().is_absolute(entry) {
                    p.file(PathBuf::from(entry), Format::Yaml);
                } else {
                    invalid = true;
                }
            }
            if invalid {
                p.invalid("GOOSE_ADDITIONAL_CONFIG_FILES");
            }
        }
        match p.platform() {
            ConfigPlatform::MacOs | ConfigPlatform::Linux => {
                p.file(machine(&["etc", "goose", "config.yaml"]), Format::Yaml);
            }
            ConfigPlatform::Windows => {
                if let PathVar::Valid(dir) = p.path_var("PROGRAMDATA") {
                    p.file(join(&dir, &["goose", "config.yaml"]), Format::Yaml);
                    p.file(join(&dir, &["Block", "goose", "config", "config.yaml"]), Format::Yaml);
                }
            }
        }
    }

    /// Kimi Code 2.x reads `~/.kimi-code`; the 1.x `kimi-cli` read `~/.kimi`,
    /// consulted only while `KIMI_CODE_HOME` is unset.
    pub(crate) static KIMI: DefaultModelSpec = DefaultModelSpec {
        variables: &["KIMI_CODE_HOME", "KIMI_SHARE_DIR"],
        project_scoped: false,
        project_config_off: None,
        extract: Extract::Paths(&[&["default_model"]]),
        plan: kimi,
    };

    fn kimi(p: &mut Planner<'_, '_>) {
        match p.path_var("KIMI_CODE_HOME") {
            PathVar::Valid(dir) => p.file(dir.join("config.toml"), Format::Toml),
            // Set but unusable: Kimi Code still owns the lookup, so the
            // legacy layout is not consulted.
            PathVar::Invalid => {
                if let Some(file) = p.home(&[".kimi-code", "config.toml"]) {
                    p.file(file, Format::Toml);
                }
            }
            PathVar::Unset => {
                if let Some(file) = p.home(&[".kimi-code", "config.toml"]) {
                    p.file(file, Format::Toml);
                }
                if let Some(dir) = p.dir_or_home("KIMI_SHARE_DIR", &[".kimi"]) {
                    p.file(dir.join("config.toml"), Format::Toml);
                    p.file(dir.join("config.json"), Format::Json);
                }
            }
        }
    }

    pub(crate) static OPENCODE: DefaultModelSpec = DefaultModelSpec {
        variables: &["PROGRAMDATA", "OPENCODE_CONFIG_CONTENT", "OPENCODE_CONFIG_DIR", "OPENCODE_CONFIG", "XDG_CONFIG_HOME"],
        project_scoped: true,
        project_config_off: None,
        extract: Extract::Paths(&[&["model"]]),
        plan: opencode,
    };

    fn opencode(p: &mut Planner<'_, '_>) {
        if let Some(dir) = p.system_dir("opencode", "opencode", "opencode") {
            p.files(&dir, &["opencode.jsonc", "opencode.json"]);
        }
        p.inline("OPENCODE_CONFIG_CONTENT");
        if let PathVar::Valid(dir) = p.path_var("OPENCODE_CONFIG_DIR") {
            p.files(&dir, &["opencode.jsonc", "opencode.json"]);
        }
        for dir in p.project_walk() {
            p.files(&dir, &["opencode.jsonc", "opencode.json"]);
            p.files(&dir.join(".opencode"), &["opencode.jsonc", "opencode.json"]);
        }
        custom_file(p, "OPENCODE_CONFIG");
        if let Some(dir) = p.xdg_config() {
            p.files(&dir.join("opencode"), &["opencode.jsonc", "opencode.json", "config.json"]);
        }
    }

    fn custom_file(p: &mut Planner<'_, '_>, name: &'static str) {
        if let PathVar::Valid(file) = p.path_var(name) {
            let format = Format::json_by_name(&file.to_string_lossy());
            p.file(file, format);
        }
    }

    /// Kilo is an OpenCode fork; it reads both families' file names.
    pub(crate) static KILO: DefaultModelSpec = DefaultModelSpec {
        variables: &[
            "PROGRAMDATA",
            "KILO_CONFIG_CONTENT",
            "KILO_CONFIG_DIR",
            "KILO_DISABLE_PROJECT_CONFIG",
            "KILO_CONFIG",
            "XDG_CONFIG_HOME",
        ],
        project_scoped: true,
        project_config_off: None,
        extract: Extract::Paths(&[&["model"]]),
        plan: kilo,
    };

    fn kilo(p: &mut Planner<'_, '_>) {
        if let Some(dir) = p.system_dir("kilo", "kilo", "kilo") {
            p.files(&dir, &["kilo.jsonc", "kilo.json", "opencode.jsonc", "opencode.json"]);
        }
        p.inline("KILO_CONFIG_CONTENT");
        if let PathVar::Valid(dir) = p.path_var("KILO_CONFIG_DIR") {
            p.files(&dir, &["opencode.jsonc", "opencode.json", "kilo.jsonc", "kilo.json"]);
        }
        if !matches!(p.var("KILO_DISABLE_PROJECT_CONFIG"), Ok(Some(value)) if is_truthy(value.trim())) {
            let names = ["kilo.jsonc", "kilo.json", "opencode.jsonc", "opencode.json"];
            for dir in p.project_walk() {
                p.files(&dir, &names);
                p.files(&dir.join(".kilo"), &names);
                p.files(&dir.join(".kilocode"), &names);
            }
        }
        custom_file(p, "KILO_CONFIG");
        if let Some(dir) = p.xdg_config() {
            p.files(&dir.join("kilo"), &["opencode.jsonc", "opencode.json", "kilo.jsonc", "kilo.json", "config.json"]);
        }
    }

    /// A flag variable's value read as set: anything but a blank or a
    /// spelled-out false.
    fn is_truthy(value: &str) -> bool {
        !["0", "false", "no", "off"].iter().any(|off| value.eq_ignore_ascii_case(off))
    }

    pub(crate) static PI: DefaultModelSpec = DefaultModelSpec {
        variables: &["PI_CODING_AGENT_DIR"],
        project_scoped: true,
        // Claudine's structured Pi launch passes it (a companion flag).
        project_config_off: Some("--no-approve"),
        extract: Extract::PiMerge,
        plan: pi,
    };

    fn pi(p: &mut Planner<'_, '_>) {
        if let Some(root) = p.project_root() {
            p.file(join(&root, &[".pi", "settings.json"]), Format::Json);
        }
        if let Some(dir) = p.dir_or_home("PI_CODING_AGENT_DIR", &[".pi", "agent"]) {
            p.file(dir.join("settings.json"), Format::Json);
        }
    }

    pub(crate) static ANTIGRAVITY: DefaultModelSpec = DefaultModelSpec {
        variables: &[],
        project_scoped: false,
        project_config_off: None,
        extract: Extract::Paths(&[&["model"]]),
        plan: antigravity,
    };

    fn antigravity(p: &mut Planner<'_, '_>) {
        if let Some(file) = p.home(&[".gemini", "antigravity-cli", "settings.json"]) {
            p.file(file, Format::Json);
        }
    }
}
