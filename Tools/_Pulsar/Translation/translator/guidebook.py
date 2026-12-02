"""Lossless parser, segmenter, validator, and reconstructor for SS14 ServerInfo Guidebook XML & TXT files.

SS14 Guidebook `.xml` files are pseudo-XAML ("shitty rich-text / pseudo-xaml" in DocumentParsingManager.cs)
that allow raw `&` characters inside text (e.g. `## Uplink & Activation`), so standard XML parsers reject
valid files. This module tokenizes comments and `<...>` tags losslessly with regex, keeping every tag,
comment, and non-translatable attribute (`Entity`, `State`, `Scale`, `Margin`, `Color`, `Command`, etc.)
byte-for-byte intact while extracting ONLY:
1. Translatable text blocks outside tags/comments (chunked cleanly for LLM batches).
2. Translatable tag attributes: `Caption="..."` on `<GuideEntityEmbed>` and `Text="..."` on `<CommandButton>`.
3. Paragraphs of plain/markup `.txt` ServerInfo files (`Intro.txt`, `Gameplay.txt`, `Sandbox.txt`).
"""

from __future__ import annotations

import re
from dataclasses import dataclass, field
from pathlib import Path


# Tokenize XML comments and tags while preserving everything outside verbatim.
_XML_TOKEN_RE = re.compile(r"(<!--[\s\S]*?-->|<[^>]+>)")

# Match opening/self-closing tag name and its attribute body.
_TAG_HEAD_RE = re.compile(r"^<([A-Za-z][A-Za-z0-9_:-]*)(\s[\s\S]*?)?(/?)>$")

# Match XML attribute `Name="Value"` or `Name='Value'`.
_ATTR_RE = re.compile(r"""(\b[A-Za-z][A-Za-z0-9_:-]*\s*=\s*)(["'])([\s\S]*?)\2""")

# Only these `(TagName, AttrName)` pairs contain human-visible UI text.
TRANSLATABLE_XML_ATTRS: dict[str, set[str]] = {
    "GuideEntityEmbed": {"Caption"},
    "CommandButton": {"Text"},
}

# ServerInfo .txt files shown in the client RulesAndInfoWindow (README.txt is developer docs).
TRANSLATABLE_SERVERINFO_TXT: set[str] = {
    "Intro.txt",
    "Gameplay.txt",
    "Sandbox.txt",
}

_HAS_LETTER_RE = re.compile(r"[A-Za-zА-Яа-яЁё]")
_HEADING_PREFIX_RE = re.compile(r"^(#{1,6})\s+")
_KEYBIND_RE = re.compile(r'\[keybind="([^"]+)"\]')
_PROTODATA_RE = re.compile(r"\[protodata=[^\]]+\]")
_TEXTLINK_RE = re.compile(r'\[textlink="([^"]*)"\s+link="([^"]+)"\]')
_BBCODE_COLOR_OPEN_RE = re.compile(r"\[color=([^\]]+)\]")
_BBCODE_SIMPLE_TAGS = ("bold", "italic", "bolditalic")
_STRAY_XML_TAG_RE = re.compile(r"</?(?:Document|Box|Table|ColorBox|Guide[A-Za-z]+|CommandButton)\b")


@dataclass(frozen=True)
class GuideSegment:
    """One translatable unit extracted from a ServerInfo `.xml` or `.txt` file."""

    key: str  # e.g. "seg-0001" or "attr-0003"
    attr: str  # "" for text block, "caption" / "text" for XML attributes
    source_text: str
    indent: str = ""
    context: dict[str, str] = field(default_factory=dict)


@dataclass
class _Piece:
    """Internal token used for 100% lossless file reconstruction."""

    kind: str  # "raw" | "text_seg" | "attr_seg"
    raw: str = ""
    seg_key: str = ""
    seg_attr: str = ""
    indent: str = ""
    quote: str = '"'


def _has_translatable_text(text: str) -> bool:
    """Return True if text contains human-readable letters outside pure BBCode/keybind tags."""
    stripped = _PROTODATA_RE.sub("", text)
    stripped = _KEYBIND_RE.sub("", stripped)
    stripped = re.sub(r"\[/?[a-zA-Z0-9_=#\"'\s-]+\]", "", stripped)
    return bool(_HAS_LETTER_RE.search(stripped))


def _dedent_block(block: str) -> tuple[str, str]:
    """Strip common leading horizontal whitespace from non-empty lines, returning `(indent, clean_text)`."""
    lines = block.split("\n")
    non_empty = [ln for ln in lines if ln.strip()]
    if not non_empty:
        return ("", "")

    prefixes = [ln[: len(ln) - len(ln.lstrip(" \t"))] for ln in non_empty]
    common = prefixes[0]
    for p in prefixes[1:]:
        while common and not p.startswith(common):
            common = common[:-1]

    cleaned_lines = [ln[len(common) :] if ln.startswith(common) else ln for ln in lines]
    return (common, "\n".join(cleaned_lines).rstrip("\r\n"))


def _reindent_block(translated: str, indent: str) -> str:
    """Restore original indentation on every non-empty line."""
    if not indent:
        return translated
    out_lines: list[str] = []
    for ln in translated.split("\n"):
        if ln.strip():
            out_lines.append(f"{indent}{ln}")
        else:
            out_lines.append("")
    return "\n".join(out_lines)


def _split_long_paragraph(block: str, max_chars: int = 1400) -> list[str]:
    """Split an oversized block (e.g. long bullet list in SLCrimeList.xml) on line boundaries."""
    if len(block) <= max_chars:
        return [block]
    lines = block.split("\n")
    chunks: list[str] = []
    cur: list[str] = []
    cur_len = 0
    for ln in lines:
        if cur and cur_len + len(ln) + 1 > max_chars:
            chunks.append("\n".join(cur))
            cur = [ln]
            cur_len = len(ln)
        else:
            cur.append(ln)
            cur_len += len(ln) + 1
    if cur:
        chunks.append("\n".join(cur))
    return chunks


def _parse_text_chunk(
    raw_text: str,
    pieces: list[_Piece],
    segments: list[GuideSegment],
    seg_counter: list[int],
    *,
    file_title: str,
    max_block_chars: int = 1400,
) -> None:
    """Split raw text (between XML tags or inside a `.txt` file) into lossless pieces + segments."""
    if not raw_text.strip():
        pieces.append(_Piece(kind="raw", raw=raw_text))
        return

    parts = re.split(r"(\n[ \t]*\n+)", raw_text)
    for part in parts:
        if not part:
            continue
        if not part.strip():
            pieces.append(_Piece(kind="raw", raw=part))
            continue

        lead_match = re.match(r"^([ \t]*\n)+", part)
        lead_nl = lead_match.group(0) if lead_match else ""
        rest = part[len(lead_nl) :]

        trail_match = re.search(r"(\n[ \t]*)+$", rest)
        trail_nl = trail_match.group(0) if trail_match else ""
        core = rest[: len(rest) - len(trail_nl)] if trail_nl else rest

        if lead_nl:
            pieces.append(_Piece(kind="raw", raw=lead_nl))

        sub_blocks = _split_long_paragraph(core, max_chars=max_block_chars)
        for idx, sub in enumerate(sub_blocks):
            if idx > 0:
                pieces.append(_Piece(kind="raw", raw="\n"))
            indent, clean = _dedent_block(sub)
            if not clean.strip() or not _has_translatable_text(clean):
                pieces.append(_Piece(kind="raw", raw=sub))
                continue

            seg_counter[0] += 1
            key = f"seg-{seg_counter[0]:04d}"
            ctx: dict[str, str] = {"guide": file_title}
            stripped_clean = clean.lstrip()
            if _HEADING_PREFIX_RE.match(stripped_clean):
                ctx["element"] = "heading"
            elif stripped_clean.startswith("- "):
                ctx["element"] = "list"
            else:
                ctx["element"] = "paragraph"

            segments.append(
                GuideSegment(
                    key=key,
                    attr="",
                    source_text=clean,
                    indent=indent,
                    context=ctx,
                )
            )
            pieces.append(
                _Piece(
                    kind="text_seg",
                    raw=sub,
                    seg_key=key,
                    seg_attr="",
                    indent=indent,
                )
            )

        if trail_nl:
            pieces.append(_Piece(kind="raw", raw=trail_nl))


def _parse_xml_tag(
    tag_raw: str,
    pieces: list[_Piece],
    segments: list[GuideSegment],
    attr_counter: list[int],
    *,
    file_title: str,
) -> None:
    """Inspect a single `<...>` tag; extract only whitelisted UI attributes (`Caption`, `Text`)."""
    m = _TAG_HEAD_RE.match(tag_raw)
    if not m:
        pieces.append(_Piece(kind="raw", raw=tag_raw))
        return

    tag_name = m.group(1)
    allowed_attrs = TRANSLATABLE_XML_ATTRS.get(tag_name)
    if not allowed_attrs:
        pieces.append(_Piece(kind="raw", raw=tag_raw))
        return

    entity_m = re.search(r'\bEntity\s*=\s*"([^"]+)"', tag_raw)
    entity_hint = entity_m.group(1) if entity_m else ""

    cursor = 0
    for am in _ATTR_RE.finditer(tag_raw):
        attr_prefix = am.group(1)
        attr_name = attr_prefix.split("=", 1)[0].strip()
        quote = am.group(2)
        val = am.group(3)

        if attr_name not in allowed_attrs:
            continue
        if not val.strip() or not _has_translatable_text(val):
            continue

        val_start, val_end = am.span(3)
        pieces.append(_Piece(kind="raw", raw=tag_raw[cursor:val_start]))

        attr_counter[0] += 1
        key = f"attr-{attr_counter[0]:04d}"
        attr_lower = attr_name.lower()
        ctx: dict[str, str] = {
            "guide": file_title,
            "xml_tag": tag_name,
            "xml_attr": attr_name,
        }
        if entity_hint:
            ctx["entity"] = entity_hint

        segments.append(
            GuideSegment(
                key=key,
                attr=attr_lower,
                source_text=val,
                indent="",
                context=ctx,
            )
        )
        pieces.append(
            _Piece(
                kind="attr_seg",
                raw=val,
                seg_key=key,
                seg_attr=attr_lower,
                quote=quote,
            )
        )
        cursor = val_end

    if cursor < len(tag_raw):
        pieces.append(_Piece(kind="raw", raw=tag_raw[cursor:]))


@dataclass
class ParsedGuideFile:
    """Parsed ServerInfo file ready for DB sync or lossless translation reconstruction."""

    segments: list[GuideSegment]
    _pieces: list[_Piece]

    def render(self, translations: dict[tuple[str, str], str]) -> str:
        """Reconstruct the full `.xml` / `.txt` content substituting translated segments.

        Any segment missing from `translations` cleanly falls back to its original source text.
        """
        out: list[str] = []
        for p in self._pieces:
            if p.kind == "raw":
                out.append(p.raw)
            elif p.kind == "text_seg":
                tr = translations.get((p.seg_key, p.seg_attr))
                if tr is None:
                    out.append(p.raw)
                else:
                    out.append(_reindent_block(tr.strip("\r\n"), p.indent))
            elif p.kind == "attr_seg":
                tr = translations.get((p.seg_key, p.seg_attr))
                if tr is None:
                    out.append(p.raw)
                else:
                    safe = " ".join(tr.splitlines()).strip()
                    if p.quote == '"':
                        safe = safe.replace('"', "&quot;")
                    elif p.quote == "'":
                        safe = safe.replace("'", "&apos;")
                    out.append(safe)
        return "".join(out)


def parse_guidebook_content(text: str, *, is_xml: bool, file_title: str = "") -> ParsedGuideFile:
    """Parse a ServerInfo `.xml` or `.txt` string into translatable segments + reconstruction pieces."""
    normalized = text.replace("\r\n", "\n")
    pieces: list[_Piece] = []
    segments: list[GuideSegment] = []
    seg_counter = [0]
    attr_counter = [0]

    if not is_xml:
        _parse_text_chunk(normalized, pieces, segments, seg_counter, file_title=file_title)
        return ParsedGuideFile(segments=segments, _pieces=pieces)

    cursor = 0
    for m in _XML_TOKEN_RE.finditer(normalized):
        if m.start() > cursor:
            _parse_text_chunk(
                normalized[cursor : m.start()],
                pieces,
                segments,
                seg_counter,
                file_title=file_title,
            )
        tok = m.group(0)
        if tok.startswith("<!--"):
            pieces.append(_Piece(kind="raw", raw=tok))
        else:
            _parse_xml_tag(tok, pieces, segments, attr_counter, file_title=file_title)
        cursor = m.end()

    if cursor < len(normalized):
        _parse_text_chunk(
            normalized[cursor:],
            pieces,
            segments,
            seg_counter,
            file_title=file_title,
        )

    return ParsedGuideFile(segments=segments, _pieces=pieces)


def parse_guidebook_file(path: Path) -> ParsedGuideFile:
    text = path.read_text(encoding="utf-8-sig")
    return parse_guidebook_content(
        text,
        is_xml=(path.suffix.lower() == ".xml"),
        file_title=path.stem,
    )


def iter_server_info_files(server_info_root: Path) -> list[Path]:
    """Return all translatable `.xml` guidebooks and whitelisted `.txt` ServerInfo files."""
    if not server_info_root.is_dir():
        return []
    files: list[Path] = []
    for p in sorted(server_info_root.rglob("*")):
        if not p.is_file():
            continue
        suf = p.suffix.lower()
        if suf == ".xml":
            files.append(p)
        elif suf == ".txt" and p.name in TRANSLATABLE_SERVERINFO_TXT and p.parent == server_info_root:
            files.append(p)
    return files


def validate_guidebook_translation(
    source: str,
    translated: str,
    *,
    is_attr: bool = False,
) -> list[str]:
    """Validate a translated guidebook text block or XML attribute against its English source."""
    warnings: list[str] = []
    tr = translated.strip()
    if not tr:
        return ["Empty guidebook translation."]

    if is_attr:
        if "\n" in tr:
            warnings.append("XML attribute translation must be single-line.")
        if "<" in tr or ">" in tr:
            warnings.append("XML attribute translation contains raw `<` or `>` characters.")
        return warnings

    # 1. Stray XML tags invented inside text blocks
    if _STRAY_XML_TAG_RE.search(tr):
        warnings.append("Translation introduced raw XML layout tags (`<Box>`, `<GuideEntityEmbed>`, etc.) inside a text block.")

    # 2. Keybinds must be preserved verbatim
    src_kb = sorted(_KEYBIND_RE.findall(source))
    tr_kb = sorted(_KEYBIND_RE.findall(tr))
    if src_kb != tr_kb:
        warnings.append(f"Mismatch in [keybind=...] tags: expected {src_kb}, got {tr_kb}.")

    # 3. Protodata placeholders must be preserved verbatim
    src_pd = sorted(_PROTODATA_RE.findall(source))
    tr_pd = sorted(_PROTODATA_RE.findall(tr))
    if src_pd != tr_pd:
        warnings.append(f"Mismatch in [protodata=...] tags: expected {len(src_pd)}, got {len(tr_pd)}.")

    # 4. Textlink targets (`link="..."`) must be preserved verbatim (while display text is translated!)
    src_links = sorted(m.group(2) for m in _TEXTLINK_RE.finditer(source))
    tr_links = sorted(m.group(2) for m in _TEXTLINK_RE.finditer(tr))
    if src_links != tr_links:
        warnings.append(f'Mismatch in [textlink="..." link="..."] targets: expected {src_links}, got {tr_links}.')

    # 5. Balanced [color=...] / [/color] and simple BBCode tags (only flag imbalance if source was balanced)
    src_color_open = len(_BBCODE_COLOR_OPEN_RE.findall(source))
    src_color_close = source.count("[/color]")
    tr_color_open = len(_BBCODE_COLOR_OPEN_RE.findall(tr))
    tr_color_close = tr.count("[/color]")
    if src_color_open == src_color_close and tr_color_open != tr_color_close:
        warnings.append(f"Unbalanced [color] tags ({tr_color_open} open vs {tr_color_close} close).")
    elif src_color_open > 0 and tr_color_open == 0:
        warnings.append(f"All {src_color_open} [color=...] tags from source were dropped.")

    for tag in _BBCODE_SIMPLE_TAGS:
        so = source.count(f"[{tag}]")
        sc = source.count(f"[/{tag}]")
        to = tr.count(f"[{tag}]")
        tc = tr.count(f"[/{tag}]")
        if so == sc and to != tc:
            warnings.append(f"Unbalanced [{tag}] tags ({to} open vs {tc} close).")

    # 6. Markdown heading level preservation on single-line headings
    src_h = _HEADING_PREFIX_RE.match(source.strip())
    if src_h and "\n" not in source.strip():
        tr_h = _HEADING_PREFIX_RE.match(tr)
        if not tr_h or tr_h.group(1) != src_h.group(1):
            warnings.append(f"Heading prefix `{src_h.group(1)} ` was changed or removed.")

    return warnings
