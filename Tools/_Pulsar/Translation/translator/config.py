"""Configuration loader for Space Station Pulsar translation tool."""

from __future__ import annotations

import json
import os
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any


TOOL_DIR = Path(__file__).resolve().parent.parent


def detect_repo_root(start: Path | None = None) -> Path:
    """Walk upward from TOOL_DIR (or start) until Resources/Locale is found."""
    cur = (start or TOOL_DIR).resolve()
    for parent in [cur, *cur.parents]:
        if (parent / "Resources" / "Locale").is_dir() and (parent / "Resources" / "Prototypes").is_dir():
            return parent
    return TOOL_DIR.parents[2]


@dataclass
class ProviderConfig:
    name: str
    type: str  # "openai_compat" | "ollama"
    base_url: str
    model: str
    api_key_env: str = ""
    api_key: str = ""
    site_url: str = ""
    app_name: str = "Space Station Pulsar Translator"
    num_ctx: int = 8192

    def resolve_api_key(self) -> str:
        if self.api_key:
            return self.api_key
        if self.api_key_env:
            return os.environ.get(self.api_key_env, "")
        return ""


@dataclass
class TranslationSettings:
    batch_size: int = 15
    max_chars_per_batch: int = 6000
    temperature: float = 0.35
    two_pass: bool = False
    max_retries: int = 3
    timeout_seconds: int = 180
    auto_repair_fluent: bool = True


@dataclass
class AppConfig:
    source_lang: str = "en-US"
    target_lang: str = "ru-RU"
    provider: str = "openrouter"
    providers: dict[str, ProviderConfig] = field(default_factory=dict)
    translation: TranslationSettings = field(default_factory=TranslationSettings)
    repo_root: Path = field(default_factory=detect_repo_root)
    locale_dir: str = "Resources/Locale"
    engine_locale_dir: str = "RobustToolbox/Resources/Locale"
    engine_locale_prefix: str = "robust-toolbox"
    prototypes_dir: str = "Resources/Prototypes"
    server_info_dir: str = "Resources/ServerInfo"
    server_info_locale_prefix: str = "server-info"
    maps_dir: str = "Resources/Maps"
    state_dir: str = ".state"
    tool_dir: Path = field(default_factory=lambda: TOOL_DIR)

    @property
    def locale_root(self) -> Path:
        return self.repo_root / self.locale_dir

    @property
    def source_locale_dir(self) -> Path:
        return self.locale_root / self.source_lang

    @property
    def engine_source_locale_dir(self) -> Path:
        return self.repo_root / self.engine_locale_dir / self.source_lang

    @property
    def target_locale_dir(self) -> Path:
        return self.locale_root / self.target_lang

    @property
    def server_info_root(self) -> Path:
        return self.repo_root / self.server_info_dir

    @property
    def maps_root(self) -> Path:
        return self.repo_root / self.maps_dir

    def is_server_info_rel_path(self, rel_path: str) -> bool:
        prefix = f"{self.server_info_locale_prefix}/"
        return bool(self.server_info_locale_prefix) and rel_path.startswith(prefix)

    def resolve_source_server_info(self, rel_path: str) -> Path:
        """Resolve a DB `server-info/...` `rel_path` back to its source file in `Resources/ServerInfo/`."""
        prefix = f"{self.server_info_locale_prefix}/"
        if self.server_info_locale_prefix and rel_path.startswith(prefix):
            return self.server_info_root / rel_path[len(prefix) :]
        return self.server_info_root / rel_path

    def resolve_source_ftl(self, rel_path: str) -> Path:
        """Resolve a DB `rel_path` back to its source `.ftl` (content or RobustToolbox)."""
        prefix = f"{self.engine_locale_prefix}/"
        if self.engine_locale_prefix and rel_path.startswith(prefix):
            return self.engine_source_locale_dir / rel_path[len(prefix) :]
        return self.source_locale_dir / rel_path

    @property
    def prototypes_root(self) -> Path:
        return self.repo_root / self.prototypes_dir

    @property
    def state_root(self) -> Path:
        p = Path(self.state_dir)
        return p if p.is_absolute() else (self.tool_dir / p)

    @property
    def db_path(self) -> Path:
        return self.state_root / f"{self.target_lang}.sqlite3"

    @property
    def glossary_path(self) -> Path:
        candidate = self.tool_dir / f"glossary.{self.target_lang}.json"
        if candidate.is_file():
            return candidate
        return self.tool_dir / f"glossary.{self.target_lang}.json"

    def get_provider(self, name: str | None = None) -> ProviderConfig:
        key = name or self.provider
        if key not in self.providers:
            available = ", ".join(sorted(self.providers.keys()))
            raise ValueError(f"Unknown provider '{key}'. Available: {available}")
        return self.providers[key]


def _default_providers() -> dict[str, ProviderConfig]:
    return {
        "openrouter": ProviderConfig(
            name="openrouter",
            type="openai_compat",
            base_url="https://openrouter.ai/api/v1",
            api_key_env="OPENROUTER_API_KEY",
            model="anthropic/claude-sonnet-4",
            site_url="https://github.com/space-station-pulsar",
            app_name="Space Station Pulsar Translator",
        ),
        "local": ProviderConfig(
            name="local",
            type="openai_compat",
            base_url="http://localhost:1234/v1",
            api_key_env="LOCAL_LLM_API_KEY",
            api_key="local",
            model="local-model",
        ),
        "ollama": ProviderConfig(
            name="ollama",
            type="ollama",
            base_url="http://localhost:11434",
            model="qwen2.5:14b",
            num_ctx=8192,
        ),
    }


def _load_dotenv(env_path: Path) -> None:
    """Minimal .env loader (does not overwrite already-set env vars)."""
    if not env_path.is_file():
        return
    for raw in env_path.read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if not line or line.startswith("#") or "=" not in line:
            continue
        k, v = line.split("=", 1)
        k = k.strip()
        v = v.strip().strip('"').strip("'")
        if k and k not in os.environ:
            os.environ[k] = v


def load_config(
    config_path: Path | None = None,
    *,
    source_lang: str | None = None,
    target_lang: str | None = None,
    provider: str | None = None,
    model: str | None = None,
    base_url: str | None = None,
) -> AppConfig:
    """Load config from JSON file (config.json or config.example.json) + CLI overrides."""
    _load_dotenv(TOOL_DIR / ".env")

    cfg_file = config_path
    if cfg_file is None:
        local_cfg = TOOL_DIR / "config.json"
        example_cfg = TOOL_DIR / "config.example.json"
        cfg_file = local_cfg if local_cfg.is_file() else example_cfg

    raw: dict[str, Any] = {}
    if cfg_file and cfg_file.is_file():
        raw = json.loads(cfg_file.read_text(encoding="utf-8"))

    providers = _default_providers()
    for pname, pdata in raw.get("providers", {}).items():
        if not isinstance(pdata, dict):
            continue
        providers[pname] = ProviderConfig(
            name=pname,
            type=pdata.get("type", "openai_compat"),
            base_url=pdata.get("base_url", "http://localhost:1234/v1"),
            model=pdata.get("model", "local-model"),
            api_key_env=pdata.get("api_key_env", ""),
            api_key=pdata.get("api_key", ""),
            site_url=pdata.get("site_url", ""),
            app_name=pdata.get("app_name", "Space Station Pulsar Translator"),
            num_ctx=int(pdata.get("num_ctx", 8192)),
        )

    tr_raw = raw.get("translation", {})
    tr_settings = TranslationSettings(
        batch_size=int(tr_raw.get("batch_size", 15)),
        max_chars_per_batch=int(tr_raw.get("max_chars_per_batch", 6000)),
        temperature=float(tr_raw.get("temperature", 0.35)),
        two_pass=bool(tr_raw.get("two_pass", False)),
        max_retries=int(tr_raw.get("max_retries", 3)),
        timeout_seconds=int(tr_raw.get("timeout_seconds", 180)),
        auto_repair_fluent=bool(tr_raw.get("auto_repair_fluent", True)),
    )

    paths_raw = raw.get("paths", {})
    repo_root_str = paths_raw.get("repo_root", "")
    repo_root = Path(repo_root_str).resolve() if repo_root_str else detect_repo_root()

    cfg = AppConfig(
        source_lang=source_lang or raw.get("source_lang", "en-US"),
        target_lang=target_lang or raw.get("target_lang", "ru-RU"),
        provider=provider or raw.get("provider", "openrouter"),
        providers=providers,
        translation=tr_settings,
        repo_root=repo_root,
        locale_dir=paths_raw.get("locale_dir", "Resources/Locale"),
        engine_locale_dir=paths_raw.get("engine_locale_dir", "RobustToolbox/Resources/Locale"),
        engine_locale_prefix=paths_raw.get("engine_locale_prefix", "robust-toolbox"),
        prototypes_dir=paths_raw.get("prototypes_dir", "Resources/Prototypes"),
        server_info_dir=paths_raw.get("server_info_dir", "Resources/ServerInfo"),
        server_info_locale_prefix=paths_raw.get("server_info_locale_prefix", "server-info"),
        maps_dir=paths_raw.get("maps_dir", "Resources/Maps"),
        state_dir=paths_raw.get("state_dir", ".state"),
        tool_dir=TOOL_DIR,
    )

    if model or base_url:
        active = cfg.get_provider()
        if model:
            active.model = model
        if base_url:
            active.base_url = base_url

    return cfg
