"""SS14 YAML prototype extractor:
1. Entity localization extractor (`ent-<ID>`, `.desc`, `.suffix` with parent inheritance,
   without modifying `.yml` files, matching RobustToolbox LocalizationManager.Entity.cs).
2. Non-entity / component hardcoded YAML string extractor (`extract-yaml`) that generates
   kebab-case Fluent LocId keys, `.ftl` entries, and line-preserving `.yml` diffs/patches.
"""

from __future__ import annotations

import difflib
import re
from collections import deque
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any


_PROTO_START_RE = re.compile(r"^-\s+type:\s*(\S+)")
_TOP_FIELD_RE = re.compile(r"^  ([A-Za-z_][A-Za-z0-9_]*)\s*:(.*)$")
_COMP_TYPE_RE = re.compile(r"^  -\s+type:\s*(\S+)")
_ANY_FIELD_RE = re.compile(r"^(\s+)([A-Za-z_][A-Za-z0-9_]*)\s*:(.*)$")
_LIST_ITEM_RE = re.compile(r"^\s*-\s+(.+)$")
_YAML_ANCHOR_RE = re.compile(r"&([A-Za-z0-9_-]+)\s+([^\s#,\]}]+)")
_VALID_FTL_KEY_RE = re.compile(r"^-?[A-Za-z][A-Za-z0-9_-]*$")

# Fields that commonly hold user-facing text in non-entity prototypes or components
DEFAULT_HARDCODED_FIELDS = {
    "name",
    "description",
    "desc",
    "title",
    "text",
    "roleName",
    "roleDescription",
    "roleRules",
    "currentLabel",
    "examineText",
    "content",
    "message",
    "suffix",
}

_PATH_LIKE_RE = re.compile(r"^(/|[A-Za-z0-9_-]+/[A-Za-z0-9_./-]+|.*\.(rsi|png|ogg|wav|xml|yml|ftl))$", re.I)
_HEX_COLOR_RE = re.compile(r"^#[0-9a-fA-F]{3,8}$")
_NUM_RE = re.compile(r"^-?\d+(?:\.\d+)?$")
_KEBAB_KEY_RE = re.compile(r"^[a-z0-9]+(?:-[a-z0-9]+)+$")
_IDENT_RE = re.compile(r"^[A-Za-z0-9_.:-]+$")


def strip_yaml_inline_comment(raw: str) -> tuple[str, str]:
    """Split a YAML scalar tail into (value_part, comment_part) respecting quotes."""
    in_single = False
    in_double = False
    escaped = False
    for idx, ch in enumerate(raw):
        if escaped:
            escaped = False
            continue
        if in_double:
            if ch == "\\":
                escaped = True
            elif ch == '"':
                in_double = False
            continue
        if in_single:
            if ch == "'":
                in_single = False
            continue
        if ch == '"':
            in_double = True
        elif ch == "'":
            in_single = True
        elif ch == "#" and (idx == 0 or raw[idx - 1].isspace()):
            return raw[:idx].rstrip(), raw[idx:]
    return raw.rstrip(), ""


def decode_yaml_scalar(raw: str) -> str:
    """Decode a single-line YAML scalar (plain, single-quoted, or double-quoted)."""
    val, _ = strip_yaml_inline_comment(raw.strip())
    val = val.strip()
    if len(val) >= 2 and val[0] == '"' and val[-1] == '"':
        inner = val[1:-1]
        # Unescape common YAML double-quoted escapes
        inner = (
            inner.replace('\\"', '"')
            .replace("\\n", "\n")
            .replace("\\t", "\t")
            .replace("\\\\", "\\")
        )
        return inner
    if len(val) >= 2 and val[0] == "'" and val[-1] == "'":
        return val[1:-1].replace("''", "'")
    return val


def parse_yaml_inline_list(raw: str) -> list[str]:
    val, _ = strip_yaml_inline_comment(raw.strip())
    val = val.strip()
    if val.startswith("[") and val.endswith("]"):
        inner = val[1:-1].strip()
        if not inner:
            return []
        return [decode_yaml_scalar(part) for part in inner.split(",") if part.strip()]
    if val:
        return [decode_yaml_scalar(val)]
    return []


def _read_block_scalar(lines: list[str], start_idx: int, header_indent: int, style: str) -> tuple[str, int]:
    """Read a YAML `|` / `|-` / `>` / `>-` multiline block scalar."""
    collected: list[str] = []
    i = start_idx
    block_indent: int | None = None
    while i < len(lines):
        line = lines[i]
        if not line.strip():
            collected.append("")
            i += 1
            continue
        indent = len(line) - len(line.lstrip(" "))
        if indent <= header_indent:
            break
        if block_indent is None:
            block_indent = indent
        collected.append(line[block_indent:] if len(line) >= block_indent else line.lstrip(" "))
        i += 1

    while collected and collected[-1] == "":
        collected.pop()

    if style.startswith(">"):
        text = " ".join(ln.strip() for ln in collected)
    else:
        text = "\n".join(collected)
    return text, i


def _read_create_variants_values(lines: list[str], start_idx: int) -> tuple[list[str], int]:
    """Read `values: [...]` or block list under an `id: !type:CreateVariants` field."""
    values: list[str] = []
    i = start_idx
    total = len(lines)
    while i < total:
        sub = lines[i]
        stripped = sub.strip()
        if not stripped or stripped.startswith("#"):
            i += 1
            continue
        if _PROTO_START_RE.match(sub) or _TOP_FIELD_RE.match(sub):
            break
        indent = len(sub) - len(sub.lstrip(" "))
        if indent <= 2:
            break
        afm = _ANY_FIELD_RE.match(sub)
        if afm and afm.group(2) == "values":
            vtail = afm.group(3).strip()
            if vtail and not vtail.startswith("#"):
                values.extend(parse_yaml_inline_list(vtail))
                i += 1
            else:
                i += 1
                while i < total:
                    item_line = lines[i]
                    if not item_line.strip() or item_line.strip().startswith("#"):
                        i += 1
                        continue
                    item_indent = len(item_line) - len(item_line.lstrip(" "))
                    if item_indent <= indent:
                        break
                    lm = _LIST_ITEM_RE.match(item_line)
                    if lm:
                        values.append(decode_yaml_scalar(lm.group(1)))
                        i += 1
                    else:
                        break
            continue
        i += 1
    return values, i


def _resolve_yaml_alias(raw: str, anchors: dict[str, str]) -> str:
    val = raw.strip()
    if val.startswith("*"):
        return anchors.get(val[1:], "")
    if val.startswith("&"):
        parts = val.split(None, 1)
        return parts[1].strip() if len(parts) > 1 else ""
    return val


@dataclass
class EntityPrototypeInfo:
    id: str
    rel_yml_path: str
    parents: list[str] = field(default_factory=list)
    abstract: bool = False
    name: str | None = None
    description: str | None = None
    suffix: str | None = None
    localization_id: str | None = None
    components: list[str] = field(default_factory=list)
    comments: list[str] = field(default_factory=list)

    @property
    def loc_id(self) -> str:
        return self.localization_id or f"ent-{self.id}"


@dataclass
class ExtractedEntityEntry:
    rel_ftl_path: str
    key: str
    attr: str  # "" | "desc" | "suffix"
    source_text: str
    is_reference_only: bool
    context: dict[str, Any]


def yml_rel_to_ftl_rel(rel_yml_path: str) -> str:
    """Map `Entities/Clothing/Back/backpacks.yml` -> `prototypes/entities/clothing/back/backpacks.ftl`."""
    norm = rel_yml_path.replace("\\", "/").lstrip("/")
    p = Path(norm)
    lower_parts = [part.lower() for part in p.with_suffix(".ftl").parts]
    return "/".join(["prototypes", *lower_parts])


def parse_entities_in_file(yml_path: Path, prototypes_root: Path) -> list[EntityPrototypeInfo]:
    """Parse all `type: entity` prototypes in a single YAML file.

    Resolves file-local YAML scalar anchors (`&Name Value` -> `*Name`) and expands
    `id: !type:CreateVariants` into individual entity IDs, filtering out any invalid Fluent keys.
    """
    rel = yml_path.relative_to(prototypes_root).as_posix()
    lines = yml_path.read_text(encoding="utf-8-sig", errors="replace").splitlines()
    entities: list[EntityPrototypeInfo] = []

    # First pass: collect file-local YAML scalar anchors (e.g. `&BackgammonBoard BackgammonBoardTabletop`)
    anchors: dict[str, str] = {}
    for ln in lines:
        no_comment, _ = strip_yaml_inline_comment(ln)
        for am in _YAML_ANCHOR_RE.finditer(no_comment):
            anchors[am.group(1)] = decode_yaml_scalar(am.group(2))

    pending_comments: list[str] = []
    i = 0
    total = len(lines)

    while i < total:
        line = lines[i]
        stripped = line.strip()
        if not stripped:
            pending_comments.clear()
            i += 1
            continue
        if stripped.startswith("#"):
            c = stripped.lstrip("#").strip()
            if c:
                pending_comments.append(c)
            i += 1
            continue

        m = _PROTO_START_RE.match(line)
        if not m:
            i += 1
            continue

        proto_type = m.group(1)
        i += 1
        if proto_type != "entity":
            pending_comments.clear()
            while i < total and not _PROTO_START_RE.match(lines[i]):
                i += 1
            continue

        ent = EntityPrototypeInfo(id="", rel_yml_path=rel, comments=list(pending_comments))
        variant_ids: list[str] = []
        pending_comments.clear()
        in_components = False

        while i < total:
            cur = lines[i]
            if _PROTO_START_RE.match(cur):
                break
            cur_stripped = cur.strip()
            if not cur_stripped or cur_stripped.startswith("#"):
                i += 1
                continue

            fm = _TOP_FIELD_RE.match(cur)
            if fm:
                field_name = fm.group(1)
                tail = fm.group(2).strip()
                in_components = field_name == "components"

                if field_name == "id":
                    val_no_comment, _ = strip_yaml_inline_comment(tail)
                    val_no_comment = val_no_comment.strip()
                    if val_no_comment.startswith("!type:CreateVariants"):
                        v_list, i = _read_create_variants_values(lines, i + 1)
                        variant_ids = [
                            _resolve_yaml_alias(v, anchors)
                            for v in v_list
                            if _resolve_yaml_alias(v, anchors)
                        ]
                    elif val_no_comment.startswith("!"):
                        i += 1
                    else:
                        resolved = _resolve_yaml_alias(decode_yaml_scalar(tail), anchors)
                        ent.id = resolved
                        i += 1
                elif field_name == "abstract":
                    ent.abstract = decode_yaml_scalar(tail).lower() == "true"
                    i += 1
                elif field_name == "localizationId":
                    resolved = _resolve_yaml_alias(decode_yaml_scalar(tail), anchors)
                    if resolved and _VALID_FTL_KEY_RE.match(resolved):
                        ent.localization_id = resolved
                    i += 1
                elif field_name == "parent":
                    val_no_comment, _ = strip_yaml_inline_comment(tail)
                    val_no_comment = val_no_comment.strip()
                    if val_no_comment.startswith("!"):
                        i += 1
                    elif tail and not tail.startswith("#"):
                        for p in parse_yaml_inline_list(tail):
                            rp = _resolve_yaml_alias(p, anchors)
                            if rp and not rp.startswith("!"):
                                ent.parents.append(rp)
                        i += 1
                    else:
                        i += 1
                        while i < total:
                            sub = lines[i]
                            if not sub.strip() or sub.strip().startswith("#"):
                                i += 1
                                continue
                            if _PROTO_START_RE.match(sub) or _TOP_FIELD_RE.match(sub):
                                break
                            lm = _LIST_ITEM_RE.match(sub)
                            if lm:
                                rp = _resolve_yaml_alias(decode_yaml_scalar(lm.group(1)), anchors)
                                if rp and not rp.startswith("!"):
                                    ent.parents.append(rp)
                                i += 1
                            else:
                                break
                elif field_name in ("name", "description", "suffix"):
                    val_no_comment, _ = strip_yaml_inline_comment(tail)
                    val_no_comment = val_no_comment.strip()
                    if val_no_comment.startswith("!type:"):
                        # Skip YAML generator directives on text fields (cannot map 1:1 to a single string)
                        i += 1
                        continue
                    if val_no_comment in ("|", "|-", "|+", ">", ">-", ">+"):
                        val, i = _read_block_scalar(lines, i + 1, 2, val_no_comment)
                    else:
                        val = decode_yaml_scalar(tail)
                        i += 1
                    if field_name == "name":
                        ent.name = val
                    elif field_name == "description":
                        ent.description = val
                    elif field_name == "suffix":
                        ent.suffix = val
                else:
                    i += 1
                continue

            if in_components:
                cm = _COMP_TYPE_RE.match(cur)
                if cm:
                    ent.components.append(cm.group(1))
            i += 1

        candidate_ids = variant_ids if variant_ids else ([ent.id] if ent.id else [])
        for cid in candidate_ids:
            loc_key = ent.localization_id or f"ent-{cid}"
            if not _VALID_FTL_KEY_RE.match(loc_key):
                continue
            entities.append(
                EntityPrototypeInfo(
                    id=cid,
                    rel_yml_path=ent.rel_yml_path,
                    parents=list(ent.parents),
                    abstract=ent.abstract,
                    name=ent.name,
                    description=ent.description,
                    suffix=ent.suffix,
                    localization_id=ent.localization_id,
                    components=list(ent.components),
                    comments=list(ent.comments),
                )
            )

    return entities


def extract_entity_entries(
    prototypes_root: Path,
    *,
    path_filter: str | None = None,
) -> list[ExtractedEntityEntry]:
    """Scan all `Resources/Prototypes/**/*.yml` to build the full entity inheritance graph,
    then emit `ent-<ID>` entries (matching `path_filter` if given).

    Respects RobustToolbox `LocalizationManager.Entity.cs` inheritance semantics:
    - Own `name`/`description`/`suffix` -> emitted as translatable source text.
    - Inherited `name`/`description`/`suffix` -> emitted as pure Fluent references
      `{ ent-Parent }` / `{ ent-Parent.desc }` / `{ ent-Parent.suffix }` so children
      inherit localized parent strings instead of falling back to English YAML!
    """
    all_entities: dict[str, EntityPrototypeInfo] = {}
    ordered_entities: list[EntityPrototypeInfo] = []

    for yml_path in sorted(prototypes_root.rglob("*.yml")):
        for ent in parse_entities_in_file(yml_path, prototypes_root):
            all_entities[ent.id] = ent
            ordered_entities.append(ent)

    def find_ancestor_with(ent: EntityPrototypeInfo, field_name: str) -> EntityPrototypeInfo | None:
        """BFS over parent chain (matching PrototypeManager.EnumerateParents queue order)."""
        visited: set[str] = {ent.id}
        queue: deque[str] = deque(ent.parents)
        while queue:
            pid = queue.popleft()
            if pid in visited:
                continue
            visited.add(pid)
            parent = all_entities.get(pid)
            if parent is None:
                continue
            if getattr(parent, field_name) is not None:
                return parent
            for gp in parent.parents:
                if gp not in visited:
                    queue.append(gp)
        return None

    norm_filter = path_filter.replace("\\", "/").lstrip("/").lower() if path_filter else None
    results: list[ExtractedEntityEntry] = []

    for ent in ordered_entities:
        if norm_filter and not ent.rel_yml_path.lower().startswith(norm_filter):
            continue
        if not _VALID_FTL_KEY_RE.match(ent.loc_id):
            continue

        has_own_any = (ent.name is not None) or (ent.description is not None) or (ent.suffix is not None)

        # Purely structural abstract prototypes with no name/desc/suffix don't need FTL entries
        if ent.abstract and not has_own_any:
            continue

        rel_ftl = yml_rel_to_ftl_rel(ent.rel_yml_path)
        base_ctx: dict[str, Any] = {
            "yaml_file": ent.rel_yml_path,
            "prototype_id": ent.id,
            "abstract": ent.abstract,
        }
        if ent.parents:
            base_ctx["parents"] = ent.parents
        if ent.components:
            base_ctx["components"] = ent.components[:15]
        if ent.comments:
            base_ctx["comments"] = ent.comments

        # Resolve name
        name_text: str | None = None
        name_is_ref = False
        if ent.name is not None:
            name_text = ent.name
        else:
            anc = find_ancestor_with(ent, "name")
            if anc is not None and _VALID_FTL_KEY_RE.match(anc.loc_id):
                name_text = f"{{ {anc.loc_id} }}"
                name_is_ref = True
                if anc.name:
                    base_ctx["inherited_name"] = anc.name

        # Resolve description
        desc_text: str | None = None
        desc_is_ref = False
        if ent.description is not None:
            desc_text = ent.description
        else:
            anc = find_ancestor_with(ent, "description")
            if anc is not None and _VALID_FTL_KEY_RE.match(anc.loc_id):
                desc_text = f"{{ {anc.loc_id}.desc }}"
                desc_is_ref = True
                if anc.description:
                    base_ctx["inherited_desc"] = anc.description

        # Resolve suffix
        suffix_text: str | None = None
        suffix_is_ref = False
        if ent.suffix is not None:
            suffix_text = ent.suffix
        else:
            anc = find_ancestor_with(ent, "suffix")
            if anc is not None and _VALID_FTL_KEY_RE.match(anc.loc_id):
                suffix_text = f"{{ {anc.loc_id}.suffix }}"
                suffix_is_ref = True

        # Skip concrete entities that inherit literally nothing and define nothing
        if name_text is None and desc_text is None and suffix_text is None:
            continue

        # Fluent requires a value or at least one attribute; emit main value if present
        if name_text is not None:
            results.append(
                ExtractedEntityEntry(
                    rel_ftl_path=rel_ftl,
                    key=ent.loc_id,
                    attr="",
                    source_text=name_text,
                    is_reference_only=name_is_ref,
                    context=base_ctx,
                )
            )
        if desc_text is not None:
            results.append(
                ExtractedEntityEntry(
                    rel_ftl_path=rel_ftl,
                    key=ent.loc_id,
                    attr="desc",
                    source_text=desc_text,
                    is_reference_only=desc_is_ref,
                    context=base_ctx,
                )
            )
        if suffix_text is not None:
            results.append(
                ExtractedEntityEntry(
                    rel_ftl_path=rel_ftl,
                    key=ent.loc_id,
                    attr="suffix",
                    source_text=suffix_text,
                    is_reference_only=suffix_is_ref,
                    context=base_ctx,
                )
            )

    return results


# ---------------------------------------------------------------------------
# Non-entity / component hardcoded YAML string extractor & line-preserving patcher
# ---------------------------------------------------------------------------


@dataclass
class HardcodedYamlMatch:
    yml_path: Path
    rel_yml_path: str
    line_index: int  # 0-based
    proto_type: str
    proto_id: str
    component_type: str
    field_name: str
    raw_value: str
    proposed_key: str
    rel_ftl_path: str


def _to_kebab(text: str) -> str:
    s = re.sub(r"([a-z0-9])([A-Z])", r"\1-\2", text)
    s = re.sub(r"[^A-Za-z0-9]+", "-", s)
    return s.strip("-").lower()


def _looks_like_human_text(value: str, existing_loc_keys: set[str], allow_single_word: bool = False) -> bool:
    v = value.strip()
    if not v:
        return False
    if v in existing_loc_keys:
        return False
    if v.startswith("!") or v.startswith("{") or v.startswith("$"):
        return False
    if _PATH_LIKE_RE.match(v) or _HEX_COLOR_RE.match(v) or _NUM_RE.match(v):
        return False
    if v.lower() in ("true", "false", "null", "none", "[]", "{}"):
        return False
    if _KEBAB_KEY_RE.match(v):
        # Likely already a Fluent LocId (even if missing from en-US)
        return False
    if " " in v:
        # Must contain at least one letter
        return bool(re.search(r"[A-Za-zА-Яа-я]", v))
    if allow_single_word:
        # Avoid PascalCase prototype IDs unless clearly a normal word
        if _IDENT_RE.match(v) and any(c.isupper() for c in v[1:]):
            return False
        return bool(re.search(r"[A-Za-zА-Яа-я]{2,}", v))
    return False


def scan_hardcoded_yaml_strings(
    prototypes_root: Path,
    existing_loc_keys: set[str],
    *,
    path_filter: str | None = None,
    fields: set[str] | None = None,
    include_entity_components: bool = False,
    allow_single_word: bool = False,
) -> list[HardcodedYamlMatch]:
    """Find hardcoded human-readable strings in non-entity YAML prototypes (and optionally
    inside entity component fields) that can be extracted to `.ftl` and replaced with LocIds.
    """
    target_fields = fields or DEFAULT_HARDCODED_FIELDS
    norm_filter = path_filter.replace("\\", "/").lstrip("/").lower() if path_filter else None
    used_keys = set(existing_loc_keys)
    matches: list[HardcodedYamlMatch] = []

    for yml_path in sorted(prototypes_root.rglob("*.yml")):
        rel = yml_path.relative_to(prototypes_root).as_posix()
        if norm_filter and not rel.lower().startswith(norm_filter):
            continue

        lines = yml_path.read_text(encoding="utf-8-sig", errors="replace").splitlines()
        cur_type = ""
        cur_id = ""
        cur_comp = ""
        in_components = False

        for idx, line in enumerate(lines):
            stripped = line.strip()
            if not stripped or stripped.startswith("#"):
                continue

            pm = _PROTO_START_RE.match(line)
            if pm:
                cur_type = pm.group(1)
                cur_id = ""
                cur_comp = ""
                in_components = False
                continue

            tfm = _TOP_FIELD_RE.match(line)
            if tfm:
                fname = tfm.group(1)
                ftail = tfm.group(2).strip()
                if fname == "id":
                    cur_id = decode_yaml_scalar(ftail)
                elif fname == "components":
                    in_components = True
                    cur_comp = ""
                    continue
                else:
                    in_components = False

                # Skip entity top-level name/description/suffix (handled via ent-<ID>!)
                if cur_type == "entity" and fname in ("name", "description", "suffix"):
                    continue

            if in_components:
                cm = _COMP_TYPE_RE.match(line)
                if cm:
                    cur_comp = cm.group(1)
                    continue
                if cur_type == "entity" and not include_entity_components:
                    continue

            afm = _ANY_FIELD_RE.match(line)
            if not afm:
                continue
            indent_str, fname, ftail = afm.group(1), afm.group(2), afm.group(3)
            if fname not in target_fields:
                continue

            # Skip block scalars in patcher v1 to avoid risky multiline YAML rewrites
            val_no_comment, _ = strip_yaml_inline_comment(ftail.strip())
            if val_no_comment.strip() in ("", "|", "|-", "|+", ">", ">-", ">+"):
                continue

            decoded = decode_yaml_scalar(ftail)
            if not _looks_like_human_text(decoded, existing_loc_keys, allow_single_word=allow_single_word):
                continue

            # Build deterministic collision-free kebab-case Fluent key
            parts = [
                _to_kebab(cur_type or "proto"),
                _to_kebab(cur_id or Path(rel).stem),
            ]
            if cur_comp:
                parts.append(_to_kebab(cur_comp))
            parts.append(_to_kebab(fname))
            base_key = "-".join(p for p in parts if p)
            key = base_key
            suffix_num = 2
            while key in used_keys:
                key = f"{base_key}-{suffix_num}"
                suffix_num += 1
            used_keys.add(key)

            matches.append(
                HardcodedYamlMatch(
                    yml_path=yml_path,
                    rel_yml_path=rel,
                    line_index=idx,
                    proto_type=cur_type or "unknown",
                    proto_id=cur_id or Path(rel).stem,
                    component_type=cur_comp,
                    field_name=fname,
                    raw_value=decoded,
                    proposed_key=key,
                    rel_ftl_path=yml_rel_to_ftl_rel(rel),
                )
            )

    return matches


def build_yaml_patches(matches: list[HardcodedYamlMatch]) -> dict[Path, tuple[str, str, str]]:
    """Build patched YAML file contents & unified diffs for the matched hardcoded lines.

    Returns `{ yml_path: (original_text, patched_text, unified_diff) }`.
    """
    by_file: dict[Path, list[HardcodedYamlMatch]] = {}
    for m in matches:
        by_file.setdefault(m.yml_path, []).append(m)

    result: dict[Path, tuple[str, str, str]] = {}
    for yml_path, file_matches in by_file.items():
        original = yml_path.read_text(encoding="utf-8-sig")
        eol = "\r\n" if "\r\n" in original else "\n"
        lines = original.splitlines()

        for m in file_matches:
            old_line = lines[m.line_index]
            afm = _ANY_FIELD_RE.match(old_line)
            if not afm:
                continue
            indent_str, fname, ftail = afm.group(1), afm.group(2), afm.group(3)
            _, comment = strip_yaml_inline_comment(ftail)
            comment_suffix = f" {comment}" if comment else ""
            lines[m.line_index] = f"{indent_str}{fname}: {m.proposed_key}{comment_suffix}"

        patched = eol.join(lines) + (eol if original.endswith(("\n", "\r\n")) else "")
        diff_lines = list(
            difflib.unified_diff(
                original.splitlines(keepends=True),
                patched.splitlines(keepends=True),
                fromfile=f"a/{file_matches[0].rel_yml_path}",
                tofile=f"b/{file_matches[0].rel_yml_path}",
            )
        )
        result[yml_path] = (original, patched, "".join(diff_lines))

    return result
