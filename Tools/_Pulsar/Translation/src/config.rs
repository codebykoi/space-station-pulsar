//! Configuration loader for Space Station Pulsar translation tool.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, Context, Result};
use serde_json::Value;

/// Strip Windows verbatim prefix (`\\?\` / `\\?\UNC\`) returned by `fs::canonicalize`
/// so displayed and joined paths stay clean (e.g. `D:\Git\space-station-pulsar`).
pub fn strip_windows_verbatim_prefix(path: PathBuf) -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(s) = path.to_str() {
            if let Some(unc) = s.strip_prefix(r"\\?\UNC\") {
                return PathBuf::from(format!(r"\\{unc}"));
            }
            if let Some(stripped) = s.strip_prefix(r"\\?\") {
                return PathBuf::from(stripped);
            }
        }
    }
    path
}

fn join_rel(base: &Path, rel: &str) -> PathBuf {
    let mut out = base.to_path_buf();
    for seg in rel.split(['/', '\\']) {
        if !seg.is_empty() && seg != "." {
            out.push(seg);
        }
    }
    out
}

pub fn detect_tool_dir() -> PathBuf {
    if let Ok(exe) = env::current_exe() {
        let exe = strip_windows_verbatim_prefix(exe);
        for ancestor in exe.ancestors().skip(1) {
            if ancestor.join("config.example.json").is_file()
                || (ancestor.join("Cargo.toml").is_file()
                    && ancestor.join("src").is_dir())
            {
                return ancestor.to_path_buf();
            }
        }
    }

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    if manifest_dir.is_dir() {
        return strip_windows_verbatim_prefix(manifest_dir);
    }

    if let Ok(cwd) = env::current_dir() {
        let cwd = strip_windows_verbatim_prefix(cwd);
        if cwd.join("config.example.json").is_file() {
            return cwd;
        }
        let nested = cwd.join("Tools").join("_Pulsar").join("Translation");
        if nested.is_dir() {
            return nested;
        }
        return cwd;
    }

    PathBuf::from(".")
}

/// Walk upward from `start` (or tool_dir) until `Resources/Locale` and `Resources/Prototypes` are found.
pub fn detect_repo_root(start: Option<&Path>) -> PathBuf {
    let base = start
        .map(|p| p.to_path_buf())
        .unwrap_or_else(detect_tool_dir);
    let cur = strip_windows_verbatim_prefix(fs::canonicalize(&base).unwrap_or(base));
    for parent in cur.ancestors() {
        if parent.join("Resources").join("Locale").is_dir()
            && parent.join("Resources").join("Prototypes").is_dir()
        {
            return parent.to_path_buf();
        }
    }
    cur.ancestors()
        .nth(3)
        .map(|p| p.to_path_buf())
        .unwrap_or(cur)
}

#[derive(Debug, Clone)]
pub struct ProviderConfig {
    pub name: String,
    pub kind: String, // "openai_compat" | "ollama"
    pub base_url: String,
    pub model: String,
    pub api_key_env: String,
    pub api_key: String,
    pub site_url: String,
    pub app_name: String,
    pub num_ctx: u32,
}

impl ProviderConfig {
    pub fn resolve_api_key(&self) -> String {
        if !self.api_key.is_empty() {
            return self.api_key.clone();
        }
        if !self.api_key_env.is_empty() {
            return env::var(&self.api_key_env).unwrap_or_default();
        }
        String::new()
    }
}

#[derive(Debug, Clone)]
pub struct TranslationSettings {
    pub batch_size: usize,
    pub max_chars_per_batch: usize,
    pub temperature: f64,
    pub two_pass: bool,
    pub max_retries: usize,
    pub timeout_seconds: u64,
    pub auto_repair_fluent: bool,
}

impl Default for TranslationSettings {
    fn default() -> Self {
        Self {
            batch_size: 15,
            max_chars_per_batch: 6000,
            temperature: 0.35,
            two_pass: false,
            max_retries: 3,
            timeout_seconds: 180,
            auto_repair_fluent: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub source_lang: String,
    pub target_lang: String,
    pub provider: String,
    pub providers: BTreeMap<String, ProviderConfig>,
    pub translation: TranslationSettings,
    pub repo_root: PathBuf,
    pub locale_dir: String,
    pub engine_locale_dir: String,
    pub engine_locale_prefix: String,
    pub prototypes_dir: String,
    pub server_info_dir: String,
    pub server_info_locale_prefix: String,
    pub maps_dir: String,
    pub state_dir: String,
    pub tool_dir: PathBuf,
}

impl AppConfig {
    pub fn locale_root(&self) -> PathBuf {
        join_rel(&self.repo_root, &self.locale_dir)
    }

    pub fn source_locale_dir(&self) -> PathBuf {
        self.locale_root().join(&self.source_lang)
    }

    pub fn engine_source_locale_dir(&self) -> PathBuf {
        join_rel(&self.repo_root, &self.engine_locale_dir).join(&self.source_lang)
    }

    pub fn target_locale_dir(&self) -> PathBuf {
        self.locale_root().join(&self.target_lang)
    }

    pub fn server_info_root(&self) -> PathBuf {
        join_rel(&self.repo_root, &self.server_info_dir)
    }

    pub fn maps_root(&self) -> PathBuf {
        join_rel(&self.repo_root, &self.maps_dir)
    }

    pub fn is_server_info_rel_path(&self, rel_path: &str) -> bool {
        if self.server_info_locale_prefix.is_empty() {
            return false;
        }
        let prefix = format!("{}/", self.server_info_locale_prefix);
        rel_path.starts_with(&prefix)
    }

    pub fn resolve_source_server_info(&self, rel_path: &str) -> PathBuf {
        if !self.server_info_locale_prefix.is_empty() {
            let prefix = format!("{}/", self.server_info_locale_prefix);
            if let Some(rest) = rel_path.strip_prefix(&prefix) {
                return join_rel(&self.server_info_root(), rest);
            }
        }
        join_rel(&self.server_info_root(), rel_path)
    }

    pub fn resolve_source_ftl(&self, rel_path: &str) -> PathBuf {
        if !self.engine_locale_prefix.is_empty() {
            let prefix = format!("{}/", self.engine_locale_prefix);
            if let Some(rest) = rel_path.strip_prefix(&prefix) {
                return join_rel(&self.engine_source_locale_dir(), rest);
            }
        }
        join_rel(&self.source_locale_dir(), rel_path)
    }

    pub fn prototypes_root(&self) -> PathBuf {
        join_rel(&self.repo_root, &self.prototypes_dir)
    }

    pub fn state_root(&self) -> PathBuf {
        let p = PathBuf::from(&self.state_dir);
        if p.is_absolute() {
            p
        } else {
            join_rel(&self.tool_dir, &self.state_dir)
        }
    }

    pub fn db_path(&self) -> PathBuf {
        self.state_root().join(format!("{}.sqlite3", self.target_lang))
    }

    pub fn glossary_path(&self) -> PathBuf {
        self.tool_dir
            .join(format!("glossary.{}.json", self.target_lang))
    }

    pub fn get_provider(&self, name: Option<&str>) -> Result<&ProviderConfig> {
        let key = name.unwrap_or(&self.provider);
        self.providers.get(key).ok_or_else(|| {
            let available: Vec<&str> = self.providers.keys().map(|s| s.as_str()).collect();
            anyhow!(
                "Unknown provider '{}'. Available: {}",
                key,
                available.join(", ")
            )
        })
    }

    pub fn get_provider_mut(&mut self, name: Option<&str>) -> Result<&mut ProviderConfig> {
        let key = name.unwrap_or(&self.provider).to_string();
        if !self.providers.contains_key(&key) {
            let available: Vec<&str> = self.providers.keys().map(|s| s.as_str()).collect();
            return Err(anyhow!(
                "Unknown provider '{}'. Available: {}",
                key,
                available.join(", ")
            ));
        }
        Ok(self.providers.get_mut(&key).unwrap())
    }
}

fn default_providers() -> BTreeMap<String, ProviderConfig> {
    let mut map = BTreeMap::new();
    map.insert(
        "openrouter".to_string(),
        ProviderConfig {
            name: "openrouter".to_string(),
            kind: "openai_compat".to_string(),
            base_url: "https://openrouter.ai/api/v1".to_string(),
            api_key_env: "OPENROUTER_API_KEY".to_string(),
            api_key: String::new(),
            model: "anthropic/claude-sonnet-4".to_string(),
            site_url: "https://github.com/space-station-pulsar".to_string(),
            app_name: "Space Station Pulsar Translator".to_string(),
            num_ctx: 8192,
        },
    );
    map.insert(
        "local".to_string(),
        ProviderConfig {
            name: "local".to_string(),
            kind: "openai_compat".to_string(),
            base_url: "http://localhost:1234/v1".to_string(),
            api_key_env: "LOCAL_LLM_API_KEY".to_string(),
            api_key: "local".to_string(),
            model: "local-model".to_string(),
            site_url: String::new(),
            app_name: "Space Station Pulsar Translator".to_string(),
            num_ctx: 8192,
        },
    );
    map.insert(
        "ollama".to_string(),
        ProviderConfig {
            name: "ollama".to_string(),
            kind: "ollama".to_string(),
            base_url: "http://localhost:11434".to_string(),
            api_key_env: String::new(),
            api_key: String::new(),
            model: "qwen2.5:14b".to_string(),
            site_url: String::new(),
            app_name: "Space Station Pulsar Translator".to_string(),
            num_ctx: 8192,
        },
    );
    map
}

fn load_dotenv(env_path: &Path) {
    let Ok(content) = fs::read_to_string(env_path) else {
        return;
    };
    for raw in content.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let k = k.trim();
        let v = v.trim().trim_matches('"').trim_matches('\'');
        if !k.is_empty() && env::var_os(k).is_none() {
            env::set_var(k, v);
        }
    }
}

fn get_str<'a>(val: &'a Value, key: &str, default: &'a str) -> String {
    val.get(key)
        .and_then(|v| v.as_str())
        .unwrap_or(default)
        .to_string()
}

pub fn load_config(
    config_path: Option<&Path>,
    source_lang: Option<&str>,
    target_lang: Option<&str>,
    provider: Option<&str>,
    model: Option<&str>,
    base_url: Option<&str>,
) -> Result<AppConfig> {
    let tool_dir = detect_tool_dir();
    load_dotenv(&tool_dir.join(".env"));

    let cfg_file = match config_path {
        Some(p) => p.to_path_buf(),
        None => {
            let local_cfg = tool_dir.join("config.json");
            let example_cfg = tool_dir.join("config.example.json");
            if local_cfg.is_file() {
                local_cfg
            } else {
                example_cfg
            }
        }
    };

    let raw: Value = if cfg_file.is_file() {
        let text = fs::read_to_string(&cfg_file)
            .with_context(|| format!("Failed to read config file {}", cfg_file.display()))?;
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
        serde_json::from_str(text)
            .with_context(|| format!("Failed to parse JSON in {}", cfg_file.display()))?
    } else {
        Value::Object(serde_json::Map::new())
    };

    let mut providers = default_providers();
    if let Some(provs) = raw.get("providers").and_then(|v| v.as_object()) {
        for (pname, pdata) in provs {
            if !pdata.is_object() {
                continue;
            }
            providers.insert(
                pname.clone(),
                ProviderConfig {
                    name: pname.clone(),
                    kind: get_str(pdata, "type", "openai_compat"),
                    base_url: get_str(pdata, "base_url", "http://localhost:1234/v1"),
                    model: get_str(pdata, "model", "local-model"),
                    api_key_env: get_str(pdata, "api_key_env", ""),
                    api_key: get_str(pdata, "api_key", ""),
                    site_url: get_str(pdata, "site_url", ""),
                    app_name: get_str(pdata, "app_name", "Space Station Pulsar Translator"),
                    num_ctx: pdata
                        .get("num_ctx")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(8192) as u32,
                },
            );
        }
    }

    let tr_raw = raw.get("translation").unwrap_or(&Value::Null);
    let translation = TranslationSettings {
        batch_size: tr_raw
            .get("batch_size")
            .and_then(|v| v.as_u64())
            .unwrap_or(15) as usize,
        max_chars_per_batch: tr_raw
            .get("max_chars_per_batch")
            .and_then(|v| v.as_u64())
            .unwrap_or(6000) as usize,
        temperature: tr_raw
            .get("temperature")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.35),
        two_pass: tr_raw
            .get("two_pass")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        max_retries: tr_raw
            .get("max_retries")
            .and_then(|v| v.as_u64())
            .unwrap_or(3) as usize,
        timeout_seconds: tr_raw
            .get("timeout_seconds")
            .and_then(|v| v.as_u64())
            .unwrap_or(180),
        auto_repair_fluent: tr_raw
            .get("auto_repair_fluent")
            .and_then(|v| v.as_bool())
            .unwrap_or(true),
    };

    let paths_raw = raw.get("paths").unwrap_or(&Value::Null);
    let repo_root_str = get_str(paths_raw, "repo_root", "");
    let repo_root = if !repo_root_str.is_empty() {
        let p = PathBuf::from(&repo_root_str);
        strip_windows_verbatim_prefix(fs::canonicalize(&p).unwrap_or(p))
    } else {
        detect_repo_root(Some(&tool_dir))
    };

    let mut cfg = AppConfig {
        source_lang: source_lang
            .map(|s| s.to_string())
            .unwrap_or_else(|| get_str(&raw, "source_lang", "en-US")),
        target_lang: target_lang
            .map(|s| s.to_string())
            .unwrap_or_else(|| get_str(&raw, "target_lang", "ru-RU")),
        provider: provider
            .map(|s| s.to_string())
            .unwrap_or_else(|| get_str(&raw, "provider", "openrouter")),
        providers,
        translation,
        repo_root,
        locale_dir: get_str(paths_raw, "locale_dir", "Resources/Locale"),
        engine_locale_dir: get_str(
            paths_raw,
            "engine_locale_dir",
            "RobustToolbox/Resources/Locale",
        ),
        engine_locale_prefix: get_str(paths_raw, "engine_locale_prefix", "robust-toolbox"),
        prototypes_dir: get_str(paths_raw, "prototypes_dir", "Resources/Prototypes"),
        server_info_dir: get_str(paths_raw, "server_info_dir", "Resources/ServerInfo"),
        server_info_locale_prefix: get_str(
            paths_raw,
            "server_info_locale_prefix",
            "server-info",
        ),
        maps_dir: get_str(paths_raw, "maps_dir", "Resources/Maps"),
        state_dir: get_str(paths_raw, "state_dir", ".state"),
        tool_dir,
    };

    if model.is_some() || base_url.is_some() {
        let active = cfg.get_provider_mut(None)?;
        if let Some(m) = model {
            active.model = m.to_string();
        }
        if let Some(u) = base_url {
            active.base_url = u.to_string();
        }
    }

    Ok(cfg)
}
