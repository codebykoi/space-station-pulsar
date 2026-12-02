"""Extract hardcoded `MetaData.name` and `MetaData.desc` overrides from SS14 map `.yml` files.

Produces deterministic FNV-1a 64-bit Fluent keys (`map-name-<16hex>` / `map-desc-<16hex>`) that match
a lightweight C# `MapLocalizationSystem` hook at runtime — zero edits to upstream `.yml` maps and zero
merge conflicts when updating maps!
"""

from __future__ import annotations

import re
from dataclasses import dataclass, field
from pathlib import Path


_HAS_LATIN_RE = re.compile(r"[A-Za-z]")
_HAS_CYRILLIC_RE = re.compile(r"[А-Яа-яЁё]")
_PURE_CODE_RE = re.compile(r"^[A-Z0-9_.\-/:#]+$")


def fnv1a_64_hex(text: str) -> str:
    """Deterministic 64-bit FNV-1a hex digest over UTF-8 bytes (identical to C# implementation)."""
    h = 0xCBF29CE484222325
    for b in text.encode("utf-8"):
        h ^= b
        h = (h * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return f"{h:016x}"


@dataclass
class MapStringItem:
    rel_ftl_path: str  # "_pulsar/map-names.ftl" or "_pulsar/map-descs.ftl"
    key: str  # "map-name-<16hex>" or "map-desc-<16hex>"
    field_kind: str  # "name" | "desc"
    source_text: str
    maps: list[str] = field(default_factory=list)


def _unquote_yaml_scalar(raw: str) -> str:
    val = raw.strip()
    if len(val) >= 2 and val[0] == val[-1] and val[0] in ('"', "'"):
        inner = val[1:-1]
        if val[0] == '"':
            # Unescape basic YAML double-quoted escapes
            inner = (
                inner.replace('\\"', '"')
                .replace("\\\\", "\\")
                .replace("\\n", "\n")
                .replace("\\t", "\t")
            )
        else:
            inner = inner.replace("''", "'")
        return inner
    return val


def _should_translate_map_string(text: str, field_kind: str) -> bool:
    s = text.strip()
    if not s:
        return False
    # Skip if already localized in Cyrillic or contains no Latin letters at all
    if _HAS_CYRILLIC_RE.search(s) or not _HAS_LATIN_RE.search(s):
        return False
    # Skip single-character or pure technical code IDs like "APC-01" or "N2O"
    if len(s) <= 2 and field_kind == "name":
        return False
    if _PURE_CODE_RE.match(s) and " " not in s and len(s) <= 6:
        return False
    return True


def extract_map_strings(
    maps_root: Path,
    *,
    path_filter: str | None = None,
) -> tuple[list[MapStringItem], int]:
    """Scan `Resources/Maps/**/*.yml` for overridden `MetaData` `name` and `desc` fields.

    Returns `(items, maps_scanned)`.
    """
    if not maps_root.is_dir():
        return ([], 0)

    norm_filter = path_filter.replace("\\", "/").lstrip("/").lower() if path_filter else None

    names_map: dict[str, MapStringItem] = {}
    descs_map: dict[str, MapStringItem] = {}
    maps_scanned = 0

    for yml_path in sorted(maps_root.rglob("*.yml")):
        rel_map = yml_path.relative_to(maps_root).as_posix()
        if norm_filter and norm_filter not in rel_map.lower():
            continue
        maps_scanned += 1

        try:
            lines = yml_path.read_text(encoding="utf-8", errors="ignore").splitlines()
        except OSError:
            continue

        in_meta = False
        meta_indent = 0
        for line in lines:
            stripped = line.lstrip(" ")
            indent = len(line) - len(stripped)

            if stripped.startswith("- type: MetaData"):
                in_meta = True
                meta_indent = indent
                continue

            if not in_meta:
                continue

            if not stripped or stripped.startswith("#"):
                continue
            if indent <= meta_indent:
                in_meta = False
                continue

            if stripped.startswith("name:"):
                val = _unquote_yaml_scalar(stripped[5:])
                if _should_translate_map_string(val, "name"):
                    item = names_map.get(val)
                    if item is None:
                        item = MapStringItem(
                            rel_ftl_path="_pulsar/map-names.ftl",
                            key=f"map-name-{fnv1a_64_hex(val)}",
                            field_kind="name",
                            source_text=val,
                            maps=[rel_map],
                        )
                        names_map[val] = item
                    elif len(item.maps) < 5 and rel_map not in item.maps:
                        item.maps.append(rel_map)
            elif stripped.startswith("desc:"):
                val = _unquote_yaml_scalar(stripped[5:])
                if _should_translate_map_string(val, "desc"):
                    item = descs_map.get(val)
                    if item is None:
                        item = MapStringItem(
                            rel_ftl_path="_pulsar/map-descs.ftl",
                            key=f"map-desc-{fnv1a_64_hex(val)}",
                            field_kind="desc",
                            source_text=val,
                            maps=[rel_map],
                        )
                        descs_map[val] = item
                    elif len(item.maps) < 5 and rel_map not in item.maps:
                        item.maps.append(rel_map)

    items = sorted(names_map.values(), key=lambda x: x.source_text.lower()) + sorted(
        descs_map.values(), key=lambda x: x.source_text.lower()
    )
    return (items, maps_scanned)
