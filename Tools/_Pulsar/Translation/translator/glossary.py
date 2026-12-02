"""Glossary & style guide loader with batch-aware term matching."""

from __future__ import annotations

import json
import re
from dataclasses import dataclass, field
from pathlib import Path
from typing import Iterable


@dataclass
class GlossaryTerm:
    source: str
    target: str
    note: str = ""


@dataclass
class IdiomExample:
    source: str
    bad_literal: str
    good_idiomatic: str
    note: str = ""


@dataclass
class Glossary:
    language: str
    language_name: str = ""
    style_guide: list[str] = field(default_factory=list)
    terms: dict[str, GlossaryTerm] = field(default_factory=dict)
    idiom_examples: list[IdiomExample] = field(default_factory=list)
    path: Path | None = None

    def match_terms(self, texts: Iterable[str], max_terms: int = 40) -> list[GlossaryTerm]:
        """Return glossary terms relevant to the given source texts."""
        combined = "\n".join(texts).lower()
        matched: list[GlossaryTerm] = []
        for src_key, term in self.terms.items():
            # Word-boundary-ish match for short terms to avoid noisy substring hits
            pattern = r"\b" + re.escape(src_key.lower()) + r"\b"
            if re.search(pattern, combined):
                matched.append(term)
        # Always include a few core universe terms if present and space remains
        core = ["Nanotrasen", "Syndicate", "Bluespace", "Honk", "robust"]
        seen = {t.source.lower() for t in matched}
        for c in core:
            for src_key, term in self.terms.items():
                if src_key.lower() == c.lower() and src_key.lower() not in seen:
                    matched.append(term)
                    seen.add(src_key.lower())
        return matched[:max_terms]

    def add_term(self, source: str, target: str, note: str = "") -> None:
        self.terms[source] = GlossaryTerm(source=source, target=target, note=note)
        self.save()

    def save(self) -> None:
        if self.path is None:
            return
        data = {
            "language": self.language,
            "language_name": self.language_name or self.language,
            "style_guide": self.style_guide,
            "terms": {
                k: {"target": t.target, "note": t.note}
                for k, t in sorted(self.terms.items(), key=lambda kv: kv[0].lower())
            },
            "idiom_examples": [
                {
                    "source": ex.source,
                    "bad_literal": ex.bad_literal,
                    "good_idiomatic": ex.good_idiomatic,
                    "note": ex.note,
                }
                for ex in self.idiom_examples
            ],
        }
        self.path.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def load_glossary(path: Path, target_lang: str) -> Glossary:
    if not path.is_file():
        return Glossary(
            language=target_lang,
            language_name=target_lang,
            style_guide=[
                "Translate by meaning, intent, tone, and humor rather than word-for-word.",
                "Adapt idioms, puns, proverbs, and cultural jokes naturally into the target language.",
                "Preserve all Fluent variables ({$var}), references ({ ent-Foo }), and BBCode tags ([color=...]).",
            ],
            path=path,
        )

    raw = json.loads(path.read_text(encoding="utf-8"))
    terms: dict[str, GlossaryTerm] = {}
    for src, info in raw.get("terms", {}).items():
        if isinstance(info, str):
            terms[src] = GlossaryTerm(source=src, target=info)
        elif isinstance(info, dict):
            terms[src] = GlossaryTerm(
                source=src,
                target=str(info.get("target", "")),
                note=str(info.get("note", "")),
            )

    examples = [
        IdiomExample(
            source=str(ex.get("source", "")),
            bad_literal=str(ex.get("bad_literal", "")),
            good_idiomatic=str(ex.get("good_idiomatic", "")),
            note=str(ex.get("note", "")),
        )
        for ex in raw.get("idiom_examples", [])
        if isinstance(ex, dict)
    ]

    return Glossary(
        language=raw.get("language", target_lang),
        language_name=raw.get("language_name", target_lang),
        style_guide=[str(s) for s in raw.get("style_guide", [])],
        terms=terms,
        idiom_examples=examples,
        path=path,
    )
