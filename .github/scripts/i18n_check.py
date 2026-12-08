#!/usr/bin/env python3
"""Validate Fluent (.ftl) translation files and compute community coverage against en-US."""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

KEY_RE = re.compile(r"^([A-Za-z][A-Za-z0-9_-]*)\s*=", re.MULTILINE)
VAR_RE = re.compile(r"\{\s*\$([A-Za-z0-9_-]+)\s*\}")


def parse_ftl_file(path: Path) -> tuple[dict[str, set[str]], list[str]]:
    text = path.read_text(encoding="utf-8")
    errors: list[str] = []
    entries: dict[str, set[str]] = {}

    current_key: str | None = None
    current_vars: set[str] = set()
    for lineno, line in enumerate(text.splitlines(), 1):
        stripped = line.strip()
        if not stripped or stripped.startswith("#"):
            continue
        if not line.startswith((" ", "\t")):
            m = re.match(r"^([A-Za-z][A-Za-z0-9_-]*)\s*=(.*)$", line)
            if not m:
                # Allow attribute lines (e.g. .tooltip =) or section headers handled above
                if not stripped.startswith("."):
                    errors.append(f"{path}:{lineno}: invalid Fluent message line: {line}")
                continue
            key, val = m.group(1), m.group(2)
            if key in entries:
                errors.append(f"{path}:{lineno}: duplicate Fluent message key '{key}'")
            current_key = key
            current_vars = set(VAR_RE.findall(val))
            entries[current_key] = current_vars
        elif current_key is not None:
            current_vars.update(VAR_RE.findall(line))

        # Verify balanced `{` / `}` on non-comment lines
        if line.count("{") != line.count("}"):
            errors.append(f"{path}:{lineno}: unbalanced Fluent braces '{{'/'}}' in line")

    return entries, errors


def main() -> int:
    parser = argparse.ArgumentParser(description="Validate Altair Fluent locale files")
    parser.add_argument("--locales-dir", default="assets/locales")
    parser.add_argument("--strict", action="store_true", help="Fail on syntax or variable errors")
    args = parser.parse_args()

    root = Path(args.locales_dir)
    base_file = root / "en-US" / "main.ftl"
    if not base_file.is_file():
        print(f"ERROR: Missing base locale file {base_file}", file=sys.stderr)
        return 1

    base_entries, base_errs = parse_ftl_file(base_file)
    all_errors = list(base_errs)

    print(f"Base locale en-US: {len(base_entries)} message keys")
    for sub in sorted(root.iterdir()):
        if not sub.is_dir():
            continue
        ftl = sub / "main.ftl"
        if not ftl.is_file() or sub.name == "en-US":
            continue
        entries, errs = parse_ftl_file(ftl)
        all_errors.extend(errs)
        for k, vars_found in entries.items():
            if k in base_entries and vars_found != base_entries[k]:
                all_errors.append(
                    f"{ftl}: placeholder mismatch for '{k}': expected {sorted(base_entries[k])}, got {sorted(vars_found)}"
                )
        matched = len(set(entries) & set(base_entries))
        pct = int((matched * 100) / max(len(base_entries), 1))
        print(f"  - {sub.name}: {matched}/{len(base_entries)} keys ({pct}%)")

    if all_errors:
        for err in all_errors:
            print(f"ERROR: {err}", file=sys.stderr)
        if args.strict:
            return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
