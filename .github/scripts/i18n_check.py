#!/usr/bin/env python3
"""Validate Fluent (.ftl) translation files and compute community coverage against en-US."""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

PLACEABLE_RE = re.compile(r"\{([^{}]*)\}")
VAR_IN_PLACEABLE_RE = re.compile(r"\$([A-Za-z][A-Za-z0-9_-]*)")
ENTRY_HEADER_RE = re.compile(r"^(-?[A-Za-z][A-Za-z0-9_-]*)\s*=(.*)$")
ATTR_HEADER_RE = re.compile(r"^\s+\.([A-Za-z][A-Za-z0-9_-]*)\s*=(.*)$")


def configure_utf8_streams() -> None:
    """Reconfigure stdout/stderr to UTF-8 so Unicode locale names never fail on Windows cp1252."""
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            try:
                stream.reconfigure(encoding="utf-8", errors="replace")
            except OSError:
                pass


def extract_vars_from_fragment(fragment: str) -> set[str]:
    """Extract all `$variable` names referenced inside `{ ... }` Fluent placeables."""
    found: set[str] = set()
    for block in PLACEABLE_RE.findall(fragment):
        found.update(VAR_IN_PLACEABLE_RE.findall(block))
    return found


def parse_ftl_file(path: Path) -> tuple[dict[str, set[str]], list[str]]:
    try:
        text = path.read_text(encoding="utf-8-sig")
    except UnicodeDecodeError as exc:
        return {}, [f"{path}:1: file is not valid UTF-8 ({exc})"]

    errors: list[str] = []
    entries: dict[str, set[str]] = {}
    entry_has_content: dict[str, bool] = {}

    current_target: str | None = None
    current_message: str | None = None
    brace_depth = 0
    entry_start_line = 1

    for lineno, line in enumerate(text.splitlines(), 1):
        stripped = line.strip()
        if not stripped or stripped.startswith("#"):
            continue

        if not line.startswith((" ", "\t")):
            if brace_depth != 0 and current_target is not None:
                errors.append(
                    f"{path}:{entry_start_line}: unclosed Fluent '{{' in '{current_target}' before line {lineno}"
                )
                brace_depth = 0

            m = ENTRY_HEADER_RE.match(line)
            if not m:
                errors.append(f"{path}:{lineno}: invalid Fluent message line: {line}")
                current_target = None
                current_message = None
                continue

            key, val = m.group(1), m.group(2)
            if key in entries:
                errors.append(f"{path}:{lineno}: duplicate Fluent message key '{key}'")

            current_message = key
            current_target = key
            entry_start_line = lineno
            entries[current_target] = extract_vars_from_fragment(val)
            entry_has_content[current_target] = bool(val.strip())
            brace_depth += val.count("{") - val.count("}")
            if brace_depth < 0:
                errors.append(f"{path}:{lineno}: unexpected closing '}}' in '{current_target}'")
                brace_depth = 0
            continue

        # Indented continuation or attribute line
        if current_message is None:
            errors.append(f"{path}:{lineno}: unexpected indented line outside of a Fluent message")
            continue

        if brace_depth == 0:
            attr_match = ATTR_HEADER_RE.match(line)
            if attr_match:
                attr_name, attr_val = attr_match.group(1), attr_match.group(2)
                attr_key = f"{current_message}.{attr_name}"
                if attr_key in entries:
                    errors.append(f"{path}:{lineno}: duplicate Fluent attribute '{attr_key}'")
                current_target = attr_key
                entry_start_line = lineno
                entries[attr_key] = extract_vars_from_fragment(attr_val)
                entry_has_content[attr_key] = bool(attr_val.strip())
                entry_has_content[current_message] = True
                brace_depth += attr_val.count("{") - attr_val.count("}")
                if brace_depth < 0:
                    errors.append(f"{path}:{lineno}: unexpected closing '}}' in '{attr_key}'")
                    brace_depth = 0
                continue

        if current_target is not None:
            entries[current_target].update(extract_vars_from_fragment(line))
            entry_has_content[current_target] = True
            brace_depth += line.count("{") - line.count("}")
            if brace_depth < 0:
                errors.append(f"{path}:{lineno}: unexpected closing '}}' in '{current_target}'")
                brace_depth = 0

    if brace_depth != 0 and current_target is not None:
        errors.append(f"{path}:{entry_start_line}: unclosed Fluent '{{' in '{current_target}' at end of file")

    for key, has_content in entry_has_content.items():
        if not has_content:
            errors.append(f"{path}: Fluent entry '{key}' has an empty value")

    return entries, errors


def main() -> int:
    configure_utf8_streams()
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
    base_msg_keys = {k for k in base_entries if "." not in k}

    print(f"Base locale en-US: {len(base_msg_keys)} message keys ({len(base_entries)} total entries)")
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
        msg_keys = {k for k in entries if "." not in k}
        matched = len(msg_keys & base_msg_keys)
        pct = int((matched * 100) / max(len(base_msg_keys), 1))
        print(f"  - {sub.name}: {matched}/{len(base_msg_keys)} keys ({pct}%)")

    if all_errors:
        for err in all_errors:
            print(f"ERROR: {err}", file=sys.stderr)
        if args.strict:
            return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())