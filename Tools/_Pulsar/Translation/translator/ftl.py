"""Fluent (.ftl) parser, serializer, normalizer, and syntax validator tailored for SS14.

When Mozilla's `fluent.syntax` package is installed, `validate_ftl_translation`
also runs strict official Fluent AST parsing to catch subtle syntax errors.
"""

from __future__ import annotations

import re
from dataclasses import dataclass, field
from pathlib import Path

try:
    from fluent.syntax import FluentParser as _MozillaFluentParser
    from fluent.syntax import ast as _fluent_ast

    _MOZILLA_PARSER: _MozillaFluentParser | None = _MozillaFluentParser()
except ImportError:
    _MOZILLA_PARSER = None
    _fluent_ast = None


_ENTRY_RE = re.compile(r"^(-?[A-Za-z][A-Za-z0-9_-]*)\s*=(.*)$")
_ATTR_RE = re.compile(r"^[ \t]+\.([A-Za-z][A-Za-z0-9_-]*)\s*=(.*)$")
_PURE_REF_RE = re.compile(r"^\{\s*(-?[A-Za-z][A-Za-z0-9_-]*(?:\.[A-Za-z][A-Za-z0-9_-]*)?)\s*\}$")
_VAR_RE = re.compile(r"\$([A-Za-z][A-Za-z0-9_-]*)")
_TERM_REF_RE = re.compile(r"\{\s*(-[A-Za-z][A-Za-z0-9_-]*(?:\.[A-Za-z][A-Za-z0-9_-]*)?)\s*\}")
_TERM_CALL_RE = re.compile(r"(-[A-Za-z][A-Za-z0-9_-]*(?:\.[A-Za-z][A-Za-z0-9_-]*)?\s*\([^)]*\))")
_NAMED_VAR_ARG_RE = re.compile(r"(\b[A-Za-z][A-Za-z0-9_-]*\s*:\s*)\$[A-Za-z][A-Za-z0-9_-]*")
_FLUENT_ESCAPED_LBRACKET_RE = re.compile(r'\{\s*"\["\s*\}')
_BBCODE_TAG_RE = re.compile(
    r"\[(/?)([a-zA-Z][a-zA-Z0-9_-]*)(?:\s*=\s*(?:\{[^}]*\}|[^\]]*?)|\s+[^\]]*?)?(/?)\]"
)
_FUNC_RE = re.compile(r"\b([A-Z][A-Z0-9_-]*)\s*\(")
_VARIANT_MARKER_RE = re.compile(r"(\*?\[[A-Za-z0-9_.-]+\])")

# Authoritative SS14 / RobustToolbox RichText markup tags (from IMarkupTagHandler implementations)
_SS14_BBCODE_PAIRED_TAGS = {
    "bold",
    "bolditalic",
    "italic",
    "color",
    "font",
    "head",
    "mono",
    "cmdlink",
    "textlink",
    "scramble",
    "bubbleheader",
    "bubblecontent",
}
_SS14_BBCODE_SELF_CLOSING_TAGS = {
    "bullet",
    "keybind",
    "protodata",
}

# Functions registered only for en-US (or English-specific grammar) in SS14/RobustToolbox
_ENGLISH_ONLY_FUNCS = {
    "CONJUGATE-BE",
    "CONJUGATE-HAVE",
    "CONJUGATE-BASIC",
    "MAKEPLURAL",
    "MANY",
    "INDEFINITE",
}


def has_strict_fluent_parser() -> bool:
    return _MOZILLA_PARSER is not None


@dataclass
class FtlNode:
    kind: str  # "blank" | "comment" | "entry"
    text: str = ""
    key: str = ""
    is_term: bool = False
    value: str | None = None
    attributes: dict[str, str] = field(default_factory=dict)
    leading_comments: list[str] = field(default_factory=list)
    line_number: int = 1


@dataclass
class FtlDocument:
    nodes: list[FtlNode] = field(default_factory=list)

    def entries(self) -> list[FtlNode]:
        return [n for n in self.nodes if n.kind == "entry"]

    def entry_map(self) -> dict[str, FtlNode]:
        return {n.key: n for n in self.nodes if n.kind == "entry"}


def is_pure_fluent_reference(value: str) -> bool:
    """Return True if value is purely a Fluent message/attribute reference like `{ ent-Foo.desc }`."""
    return bool(_PURE_REF_RE.match(value.strip()))


def _clean_multiline_block(first_part: str, cont_lines: list[str]) -> str:
    """Normalize a Fluent pattern value from its first line + continuation lines."""
    if not cont_lines:
        return first_part.strip()

    non_empty = [ln for ln in cont_lines if ln.strip()]
    min_indent = min((len(ln) - len(ln.lstrip(" ")) for ln in non_empty), default=0)
    dedented = [ln[min_indent:] if len(ln) >= min_indent else "" for ln in cont_lines]

    first = first_part.strip()
    if first:
        lines = [first, *dedented]
    else:
        lines = dedented

    while lines and not lines[-1].strip():
        lines.pop()
    return "\n".join(lines)


def parse_ftl(content: str) -> FtlDocument:
    """Parse a Fluent (.ftl) file into structured FtlNode objects preserving comments and blanks.

    Handles SS14's Fluent patterns including column-0 `{`, `}`, and `[variant]` lines inside
    open placeable/select expressions.
    """
    lines = content.replace("\r\n", "\n").replace("\r", "\n").split("\n")
    if lines and lines[-1] == "":
        lines.pop()

    doc = FtlDocument()
    pending_comments: list[str] = []
    section_comments: list[str] = []
    i = 0
    total = len(lines)

    while i < total:
        line = lines[i]
        stripped = line.strip()

        if not stripped:
            doc.nodes.append(FtlNode(kind="blank", text="", line_number=i + 1))
            pending_comments.clear()
            i += 1
            continue

        if stripped.startswith("#"):
            doc.nodes.append(FtlNode(kind="comment", text=line, line_number=i + 1))
            comment_body = stripped.lstrip("#").strip()
            if stripped.startswith("##"):
                section_comments = [comment_body] if comment_body else []
            else:
                if comment_body:
                    pending_comments.append(comment_body)
            i += 1
            continue

        m = _ENTRY_RE.match(line)
        if not m:
            doc.nodes.append(FtlNode(kind="comment", text=line, line_number=i + 1))
            i += 1
            continue

        key = m.group(1)
        first_val = m.group(2)
        start_line = i + 1
        i += 1

        val_cont: list[str] = []
        attributes: dict[str, str] = {}
        current_attr: str | None = None
        current_attr_first = ""
        current_attr_cont: list[str] = []

        def _flush_attr() -> None:
            nonlocal current_attr, current_attr_first, current_attr_cont
            if current_attr is not None:
                attributes[current_attr] = _clean_multiline_block(current_attr_first, current_attr_cont)
                current_attr = None
                current_attr_first = ""
                current_attr_cont = []

        while i < total:
            nxt = lines[i]
            nxt_stripped = nxt.strip()

            active_first = current_attr_first if current_attr is not None else first_val
            active_cont = current_attr_cont if current_attr is not None else val_cont
            inside_braces = _is_inside_open_braces(active_first, active_cont)

            if not nxt_stripped:
                look = i + 1
                while look < total and not lines[look].strip():
                    look += 1
                if look < total:
                    look_line = lines[look]
                    look_stripped = look_line.strip()
                    if look_line.startswith((" ", "\t")) or (
                        inside_braces
                        and not look_stripped.startswith("#")
                        and not _ENTRY_RE.match(look_line)
                    ):
                        active_cont.append("")
                        i += 1
                        continue
                break

            if nxt.startswith((" ", "\t")):
                am = _ATTR_RE.match(nxt)
                if am and not inside_braces:
                    _flush_attr()
                    current_attr = am.group(1)
                    current_attr_first = am.group(2)
                    current_attr_cont = []
                else:
                    active_cont.append(nxt)
                i += 1
                continue

            # Column-0 continuation inside open `{ ... }` (e.g. `}`, `}[/color]`, `[one]`, `*[other]`)
            if inside_braces and not nxt_stripped.startswith("#") and not _ENTRY_RE.match(nxt):
                active_cont.append(nxt)
                i += 1
                continue

            # Column-0 `{` immediately starting a multiline block after `key =` or `.attr =`
            if (
                not inside_braces
                and nxt.startswith("{")
                and not active_first.strip()
                and not active_cont
            ):
                active_cont.append(nxt)
                i += 1
                continue

            break

        _flush_attr()

        value_str = _clean_multiline_block(first_val, val_cont)
        value: str | None = value_str if (value_str != "" or not attributes) else None

        entry_comments = [*section_comments, *pending_comments]
        pending_comments.clear()

        doc.nodes.append(
            FtlNode(
                kind="entry",
                key=key,
                is_term=key.startswith("-"),
                value=value,
                attributes=attributes,
                leading_comments=entry_comments,
                line_number=start_line,
            )
        )

    return doc


def _is_inside_open_braces(first: str, cont: list[str]) -> bool:
    """Return True if accumulated Fluent text currently has unclosed `{` braces."""
    text = "\n".join([first, *cont])
    depth = 0
    in_str = False
    esc = False
    for ch in text:
        if esc:
            esc = False
            continue
        if in_str:
            if ch == "\\":
                esc = True
            elif ch == '"':
                in_str = False
            continue
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth = max(0, depth - 1)
        elif ch == '"' and depth > 0:
            in_str = True
    return depth > 0


def parse_ftl_file(path: Path) -> FtlDocument:
    return parse_ftl(path.read_text(encoding="utf-8-sig"))


def _escape_continuation_line(line: str, brace_depth: int) -> str:
    """In Fluent grammar, a multiline continuation line outside `{ ... }` cannot start with
    `[`, `*`, or `.` (reserved for variant keys and attributes). Escape leading `[` / `*` / `.`
    using Fluent string-literal placeables (`{"["}`, etc.) when outside select expressions.
    """
    if brace_depth > 0 or not line:
        return line
    stripped = line.lstrip(" ")
    if not stripped:
        return line
    lead_spaces = len(line) - len(stripped)
    first_ch = stripped[0]
    if first_ch in ("[", "*", "."):
        return (" " * lead_spaces) + '{"' + first_ch + '"}' + stripped[1:]
    return line


def _advance_brace_depth(line: str, depth: int) -> int:
    in_str = False
    esc = False
    for ch in line:
        if esc:
            esc = False
            continue
        if in_str:
            if ch == "\\":
                esc = True
            elif ch == '"':
                in_str = False
            continue
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth = max(0, depth - 1)
        elif ch == '"' and depth > 0:
            in_str = True
    return depth


def format_ftl_entry(key: str, value: str | None, attributes: dict[str, str] | None = None) -> str:
    """Format a single Fluent message/term entry using SS14 4-space indentation,
    safely handling leading `[color=...]` / `*` / `.` lines per Fluent grammar.
    """
    lines: list[str] = []
    if value is None:
        lines.append(f"{key} =")
    else:
        val_lines = value.replace("\r\n", "\n").split("\n")
        if len(val_lines) == 1:
            single = val_lines[0]
            if single == "":
                lines.append(f"{key} =")
            else:
                lines.append(f"{key} = {single}")
        else:
            first = val_lines[0]
            inline_first = ("->" in first) or first.lstrip().startswith(("[", "*", "."))
            if inline_first:
                lines.append(f"{key} = {first}")
                depth = _advance_brace_depth(first, 0)
                for sub in val_lines[1:]:
                    safe_sub = _escape_continuation_line(sub, depth) if sub else ""
                    lines.append(f"    {safe_sub}" if safe_sub else "")
                    depth = _advance_brace_depth(sub, depth)
            else:
                lines.append(f"{key} =")
                depth = 0
                for sub in val_lines:
                    safe_sub = _escape_continuation_line(sub, depth) if sub else ""
                    lines.append(f"    {safe_sub}" if safe_sub else "")
                    depth = _advance_brace_depth(sub, depth)

    for attr_name, attr_val in (attributes or {}).items():
        a_lines = attr_val.replace("\r\n", "\n").split("\n")
        if len(a_lines) == 1:
            single = a_lines[0]
            if single == "":
                lines.append(f"    .{attr_name} =")
            else:
                lines.append(f"    .{attr_name} = {single}")
        else:
            first = a_lines[0]
            inline_first = ("->" in first) or first.lstrip().startswith(("[", "*", "."))
            if inline_first:
                lines.append(f"    .{attr_name} = {first}")
                depth = _advance_brace_depth(first, 0)
                for sub in a_lines[1:]:
                    safe_sub = _escape_continuation_line(sub, depth) if sub else ""
                    lines.append(f"        {safe_sub}" if safe_sub else "")
                    depth = _advance_brace_depth(sub, depth)
            else:
                lines.append(f"    .{attr_name} =")
                depth = 0
                for sub in a_lines:
                    safe_sub = _escape_continuation_line(sub, depth) if sub else ""
                    lines.append(f"        {safe_sub}" if safe_sub else "")
                    depth = _advance_brace_depth(sub, depth)

    return "\n".join(lines)


def serialize_ftl(doc: FtlDocument) -> str:
    """Serialize an FtlDocument back to valid Fluent text with a trailing newline."""
    out: list[str] = []
    for node in doc.nodes:
        if node.kind == "blank":
            out.append("")
        elif node.kind == "comment":
            out.append(node.text)
        elif node.kind == "entry":
            out.append(format_ftl_entry(node.key, node.value, node.attributes))
    text = "\n".join(out).rstrip("\n")
    return (text + "\n") if text else ""


def _extract_brace_balance(text: str) -> tuple[bool, int]:
    depth = 0
    in_str = False
    esc = False
    for ch in text:
        if esc:
            esc = False
            continue
        if in_str:
            if ch == "\\":
                esc = True
            elif ch == '"':
                in_str = False
            continue
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
            if depth < 0:
                return False, depth
        elif ch == '"' and depth > 0:
            in_str = True
    return depth == 0 and not in_str, depth


def _format_select_block(block: str) -> str:
    """Format a single `{ selector -> [v1] ... *[v2] ... }` block onto valid Fluent lines."""
    arrow_idx = block.find("->")
    if arrow_idx == -1:
        return block
    header = block[: arrow_idx + 2].rstrip()
    inner = block[arrow_idx + 2 : -1].strip()
    if not inner:
        return block

    # Split variants at top-level `*?[key]` markers outside nested `{...}`
    variants: list[tuple[str, str]] = []
    depth = 0
    in_str = False
    esc = False
    markers: list[tuple[int, int, str]] = []

    i = 0
    n = len(inner)
    while i < n:
        ch = inner[i]
        if esc:
            esc = False
            i += 1
            continue
        if in_str:
            if ch == "\\":
                esc = True
            elif ch == '"':
                in_str = False
            i += 1
            continue
        if ch == "{":
            depth += 1
            i += 1
            continue
        if ch == "}":
            depth = max(0, depth - 1)
            i += 1
            continue
        if ch == '"' and depth > 0:
            in_str = True
            i += 1
            continue
        if depth == 0 and (ch == "[" or (ch == "*" and i + 1 < n and inner[i + 1] == "[")):
            m = _VARIANT_MARKER_RE.match(inner, i)
            if m:
                tag = m.group(1)
                tag_name = tag.lstrip("*").strip("[]").lower()
                if tag_name not in _SS14_BBCODE_PAIRED_TAGS and tag_name not in _SS14_BBCODE_SELF_CLOSING_TAGS:
                    markers.append((m.start(), m.end(), tag))
                    i = m.end()
                    continue
        i += 1

    if not markers:
        return block

    for idx, (start, end, tag) in enumerate(markers):
        next_start = markers[idx + 1][0] if idx + 1 < len(markers) else len(inner)
        val = inner[end:next_start].strip()
        variants.append((tag, val))

    lines = [header]
    for tag, val in variants:
        indent = "   " if tag.startswith("*") else "    "
        lines.append(f"{indent}{tag} {val}" if val else f"{indent}{tag}")
    lines.append("}")
    return "\n".join(lines)


def normalize_fluent_select_layout(translation: str) -> str:
    """Deterministically expand inline single-line Fluent select expressions
    (e.g. `[color=brown]{ GENDER($target) -> [male] ... *[other] ... }[/color]`)
    into valid multiline Fluent syntax when Mozilla's AST parser flags missing newlines.
    """
    if not translation or "->" not in translation:
        return translation

    before_errs = _validate_with_mozilla_fluent(translation)
    if not before_errs:
        return translation

    # Walk top-level `{ ... }` blocks and reformat any containing `->`
    out: list[str] = []
    i = 0
    n = len(translation)
    while i < n:
        if translation[i] != "{":
            out.append(translation[i])
            i += 1
            continue
        start = i
        depth = 0
        in_str = False
        esc = False
        while i < n:
            ch = translation[i]
            if esc:
                esc = False
            elif in_str:
                if ch == "\\":
                    esc = True
                elif ch == '"':
                    in_str = False
            else:
                if ch == "{":
                    depth += 1
                elif ch == "}":
                    depth -= 1
                    if depth == 0:
                        i += 1
                        break
                elif ch == '"':
                    in_str = True
            i += 1
        block = translation[start:i]
        if "->" in block and block.endswith("}"):
            out.append(_format_select_block(block))
        else:
            out.append(block)

    candidate = "".join(out)
    after_errs = _validate_with_mozilla_fluent(candidate)
    if len(after_errs) < len(before_errs):
        return candidate
    return translation


def _extract_ss14_bbcode_tags(text: str) -> tuple[list[str], list[str], list[str]]:
    """Extract only genuine SS14 RichText markup tags (ignoring Fluent `[one]`/`*[other]`
    variant keys and CLI placeholders like `[seconds]`).

    Handles Fluent escaped opening brackets (`{"["}color=gray]`), spaced attributes
    (`[font size=14]`, `[color = darkred]`), self-closing tags with attributes
    (`[scramble rate=250 ... /]`), and multiline Fluent placeables inside tag values.

    Returns `(paired_open, paired_close, self_closing)`.
    """
    normalized = _FLUENT_ESCAPED_LBRACKET_RE.sub("[", text)
    paired_open: list[str] = []
    paired_close: list[str] = []
    self_closing: list[str] = []
    for m in _BBCODE_TAG_RE.finditer(normalized):
        is_close = bool(m.group(1))
        tag = m.group(2).lower()
        is_self = bool(m.group(3))
        if tag in _SS14_BBCODE_SELF_CLOSING_TAGS:
            if not is_close:
                self_closing.append(tag)
        elif tag in _SS14_BBCODE_PAIRED_TAGS:
            if is_close:
                paired_close.append(tag)
            elif is_self:
                self_closing.append(tag)
            else:
                paired_open.append(tag)
    return paired_open, paired_close, self_closing


def _relax_ss14_term_var_args(text: str) -> str:
    """Replace SS14/Linguini-specific `$var` named arguments inside Fluent term calls
    (e.g. `{-air-alarm-state-name(state: $state)}`) with a dummy string literal so
    strict Mozilla Fluent 1.0 AST parsing doesn't raise false-positive `E0014`.
    """
    if "-" not in text or "(" not in text:
        return text

    def _repl(match: re.Match[str]) -> str:
        return _NAMED_VAR_ARG_RE.sub(r'\1"__ss14_var__"', match.group(1))

    return _TERM_CALL_RE.sub(_repl, text)


def _validate_with_mozilla_fluent(translation: str) -> list[str]:
    """Run official `fluent.syntax` AST parser on a formatted synthetic Fluent message."""
    if _MOZILLA_PARSER is None or _fluent_ast is None:
        return []
    relaxed = _relax_ss14_term_var_args(translation)
    sample = format_ftl_entry("validation-check-msg", relaxed) + "\n"
    resource = _MOZILLA_PARSER.parse(sample)
    errors: list[str] = []
    for entry in resource.body:
        if isinstance(entry, _fluent_ast.Junk):
            anns = getattr(entry, "annotations", None) or []
            if anns:
                for ann in anns:
                    msg = getattr(ann, "message", str(ann))
                    code = getattr(ann, "code", "")
                    errors.append(f"Fluent AST error ({code}): {msg}")
            else:
                errors.append("Fluent AST parse error (Junk entry).")
    if len(resource.body) > 1 and not errors:
        errors.append("Fluent AST parsed translation as multiple top-level entries (check indentation/newlines).")
    return errors


def validate_ftl_translation(source: str, translation: str, target_lang: str = "ru-RU") -> list[str]:
    """Validate a translated Fluent value against its source value.

    Returns a list of human-readable warning/error strings (empty list == valid).
    """
    warnings: list[str] = []
    if translation is None:
        return ["Empty translation (None)."]

    src = source.strip()
    tr = translation.strip()

    if src and not tr:
        warnings.append("Translation is empty while source is non-empty.")
        return warnings

    # 1. Pure reference protection (e.g. `{ ent-ClothingBackpack.desc }`)
    if is_pure_fluent_reference(src):
        if tr != src:
            warnings.append(f"Pure Fluent reference was altered: expected '{src}', got '{tr}'.")
        return warnings

    # 2. Balanced `{` and `}`
    ok, _ = _extract_brace_balance(translation)
    if not ok:
        warnings.append("Unbalanced Fluent braces '{' / '}' or unclosed string literal inside placeable.")

    # 3. Official Mozilla fluent.syntax AST check (when installed)
    for ast_err in _validate_with_mozilla_fluent(translation):
        if ast_err not in warnings:
            warnings.append(ast_err)

    # 4. Preserve `$variables`
    src_vars = set(_VAR_RE.findall(source))
    tr_vars = set(_VAR_RE.findall(translation))
    missing_vars = sorted(src_vars - tr_vars)
    extra_vars = sorted(tr_vars - src_vars)
    if missing_vars:
        warnings.append(f"Missing Fluent variable(s): {', '.join('$' + v for v in missing_vars)}")
    if extra_vars:
        warnings.append(f"Unexpected Fluent variable(s) not in source: {', '.join('$' + v for v in extra_vars)}")

    # 5. Preserve Fluent term references (`{ -term-name }`) inside compound messages
    src_terms = set(_TERM_REF_RE.findall(source))
    if src_terms:
        tr_terms = set(_TERM_REF_RE.findall(translation))
        missing_terms = sorted(src_terms - tr_terms)
        if missing_terms:
            warnings.append(f"Missing Fluent term reference(s): {', '.join(missing_terms)}")

    # 6. Check select expressions (`->`) have a default variant `*[...]`
    if "->" in translation:
        if "*[" not in translation:
            warnings.append("Fluent select expression ('->') is missing a default variant '*[...]'.")

    # 7. Check genuine SS14 BBCode markup tags (ignoring Fluent variant keys and unpaired CLI `[arg]` syntax)
    src_open, src_close, src_self = _extract_ss14_bbcode_tags(source)
    tr_open, tr_close, tr_self = _extract_ss14_bbcode_tags(translation)

    # Tags genuinely paired in source are required; tags opened-but-unclosed in source
    # (either CLI args like `[color]` or upstream typos like unclosed `[bold]`) are allowed
    # to be either properly closed in translation or omitted if they were CLI placeholders.
    src_required_types = set(src_open) & set(src_close)
    src_required_open = [t for t in src_open if t in src_required_types]
    tr_has_unpaired_cli_only = (
        not tr_close
        and set(tr_open) <= (set(src_open) - set(src_close))
    )

    if not tr_has_unpaired_cli_only:
        if sorted(tr_open) != sorted(tr_close):
            warnings.append(
                f"Unbalanced SS14 BBCode tags: opened={tr_open}, closed={tr_close}."
            )
        else:
            all_tag_types = sorted(set(src_open) | set(tr_open))
            if "->" in source or "->" in translation:
                missing_types = sorted(src_required_types - set(tr_open))
                extra_types = sorted(set(tr_open) - set(src_open))
                if missing_types or extra_types:
                    warnings.append(
                        f"SS14 BBCode tag types differ from source: source={sorted(set(src_open))}, translation={sorted(set(tr_open))}."
                    )
            else:
                mismatch = False
                for t in all_tag_types:
                    tr_cnt = tr_open.count(t)
                    min_cnt = min(src_open.count(t), src_close.count(t))
                    max_cnt = src_open.count(t)
                    if tr_cnt < min_cnt or tr_cnt > max_cnt:
                        mismatch = True
                        break
                if mismatch:
                    warnings.append(
                        f"SS14 BBCode tags differ from source: source={src_required_open or src_open}, translation={tr_open}."
                    )
    if sorted(src_self) != sorted(tr_self):
        warnings.append(f"SS14 self-closing tags differ from source: source={src_self}, translation={tr_self}.")

    # 8. Warn on English-only Fluent functions in non-English target locales
    if not target_lang.lower().startswith("en"):
        used_funcs = set(_FUNC_RE.findall(translation))
        bad_funcs = sorted(used_funcs & _ENGLISH_ONLY_FUNCS)
        if bad_funcs:
            warnings.append(
                f"English-only Fluent function(s) used in {target_lang}: {', '.join(bad_funcs)}."
            )

    # 9. Catch literal `\n` accidentally emitted instead of a real newline
    if "\\n" not in source and "\\n" in translation:
        warnings.append("Literal '\\n' found in translation (expected an actual newline).")

    # 10. Check leading attribute-like line inside multiline value
    if "\n" in translation:
        for idx, line in enumerate(translation.splitlines()[1:], start=2):
            if line.startswith(".") and "=" in line:
                warnings.append(
                    f"Line {idx} starts with '.attr =' inside a value; this would be parsed as a Fluent attribute."
                )

    return warnings
