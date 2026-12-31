#!/usr/bin/env python3
"""Validate Fluent (.ftl) translation files and compute community coverage against en-US."""

from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ENTRY_HEADER_RE = re.compile(r"^(-?[A-Za-z][A-Za-z0-9_-]*)\s*=(.*)$")
ATTR_HEADER_RE = re.compile(r"^\s+\.([A-Za-z][A-Za-z0-9_-]*)\s*=(.*)$")
IDENT_CONT = set("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_-")


def configure_utf8_streams() -> None:
    """Reconfigure stdout/stderr to UTF-8 so Unicode locale names never fail on Windows cp1252."""
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            try:
                stream.reconfigure(encoding="utf-8", errors="replace")
            except OSError:
                pass


def extract_vars_from_fragment(fragment: str) -> set[str]:
    """Extract all `$variable` names inside braced Fluent placeables, including multi-line select blocks."""
    found: set[str] = set()
    brace_depth = 0
    in_string = False
    i = 0
    n = len(fragment)
    while i < n:
        ch = fragment[i]
        if in_string:
            if ch == "\\" and i + 1 < n:
                i += 2
                continue
            if ch == '"':
                in_string = False
            i += 1
            continue
        if ch == "{" :
            brace_depth += 1
            i += 1
            continue
        if ch == "}":
            if brace_depth > 0:
                brace_depth -= 1
            i += 1
            continue
        if ch == '"' and brace_depth > 0:
            in_string = True
            i += 1
            continue
        if ch == "$" and brace_depth > 0 and i + 1 < n and fragment[i + 1].isalpha():
            j = i + 2
            while j < n and fragment[j] in IDENT_CONT:
                j += 1
            found.add(fragment[i + 1 : j])
            i = j
            continue
        i += 1
    return found


def parse_ftl_file(path: Path) -> tuple[dict[str, set[str]], list[str]]:
    try:
        text = path.read_text(encoding="utf-8-sig")
    except UnicodeDecodeError as exc:
        return {}, [f"{path}:1: file is not valid UTF-8 ({exc})"]

    errors: list[str] = []
    entry_chunks: dict[str, list[str]] = {}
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
            if brace_depth > 0 and stripped.startswith("}"):
                errors.append(
                    f"{path}:{lineno}: closing '}}' for multi-line Fluent expression '{current_target}' must be indented"
                )
                entry_chunks[current_target].append(line)
                brace_depth = max(0, brace_depth + line.count("{") - line.count("}"))
                continue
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
            if key in entry_chunks:
                errors.append(f"{path}:{lineno}: duplicate Fluent message key '{key}'")

            current_message = key
            current_target = key
            entry_start_line = lineno
            entry_chunks[current_target] = [val]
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
                if attr_key in entry_chunks:
                    errors.append(f"{path}:{lineno}: duplicate Fluent attribute '{attr_key}'")
                current_target = attr_key
                entry_start_line = lineno
                entry_chunks[attr_key] = [attr_val]
                entry_has_content[attr_key] = bool(attr_val.strip())
                entry_has_content[current_message] = True
                brace_depth += attr_val.count("{") - attr_val.count("}")
                if brace_depth < 0:
                    errors.append(f"{path}:{lineno}: unexpected closing '}}' in '{attr_key}'")
                    brace_depth = 0
                continue

        if current_target is not None:
            entry_chunks[current_target].append(line)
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

    entries = {
        key: extract_vars_from_fragment("\n".join(chunks))
        for key, chunks in entry_chunks.items()
    }
    return entries, errors


LOCALE_TAG_RE = re.compile(r"^[A-Za-z]{2,3}(?:-[A-Za-z0-9]{2,8})*$")
BASE_REF_RE = re.compile(r"^[A-Za-z0-9._/-]+$")


def extract_added_locales_from_paths(paths: list[str]) -> list[str]:
    """Return newly added BCP-47 locale tags from `assets/locales/<tag>/main.ftl` paths."""
    found: list[str] = []
    seen: set[str] = set()
    for raw in paths:
        norm = raw.strip().replace("\\", "/")
        if not norm.startswith("assets/locales/") or not norm.endswith("/main.ftl"):
            continue
        rel = norm[len("assets/locales/") : -len("/main.ftl")]
        if "/" in rel or rel.lower() == "en-us" or not LOCALE_TAG_RE.match(rel):
            continue
        if rel not in seen:
            seen.add(rel)
            found.append(rel)
    return found


def detect_new_locale_dirs(base_ref: str | None = None, repo_root: Path | None = None) -> list[str]:
    """Detect newly added locale folders on pull requests via git diff (best-effort, non-blocking)."""
    ref = base_ref
    if ref is None:
        if os.environ.get("GITHUB_EVENT_NAME") != "pull_request":
            return []
        ref = os.environ.get("GITHUB_BASE_REF", "").strip()
    if not ref or not BASE_REF_RE.match(ref):
        return []
    try:
        proc = subprocess.run(
            ["git", "diff", "--name-only", "--diff-filter=A", f"origin/{ref}...HEAD", "--", "assets/locales/"],
            cwd=str(repo_root) if repo_root else None,
            text=True,
            capture_output=True,
            check=False,
            timeout=10,
        )
    except (OSError, subprocess.SubprocessError):
        return []
    if proc.returncode != 0:
        return []
    return extract_added_locales_from_paths(proc.stdout.splitlines())


PARITY_ISSUE_MARKER = "<!-- altair-i18n-parity -->"


def compute_parity_report(root: Path) -> dict[str, object]:
    """Compute missing/extra keys and placeholder mismatches for every non-en-US locale."""
    base_file = root / "en-US" / "main.ftl"
    if not base_file.is_file():
        raise FileNotFoundError(f"Missing base locale file {base_file}")

    base_entries, base_errs = parse_ftl_file(base_file)
    base_msg_keys = {k for k in base_entries if "." not in k}
    locales: list[dict[str, object]] = []
    all_errors = list(base_errs)

    for sub in sorted(root.iterdir()):
        if not sub.is_dir():
            continue
        ftl = sub / "main.ftl"
        if not ftl.is_file() or sub.name == "en-US":
            continue
        entries, errs = parse_ftl_file(ftl)
        all_errors.extend(errs)
        mismatches: list[str] = []
        for k, vars_found in sorted(entries.items()):
            if k in base_entries and vars_found != base_entries[k]:
                msg = (
                    f"{ftl}: placeholder mismatch for '{k}': "
                    f"expected {sorted(base_entries[k])}, got {sorted(vars_found)}"
                )
                all_errors.append(msg)
                mismatches.append(k)
        msg_keys = {k for k in entries if "." not in k}
        missing = sorted(base_msg_keys - msg_keys)
        extra = sorted(msg_keys - base_msg_keys)
        matched = len(msg_keys & base_msg_keys)
        pct = int((matched * 100) / max(len(base_msg_keys), 1))
        locales.append(
            {
                "tag": sub.name,
                "matched": matched,
                "total": len(base_msg_keys),
                "pct": pct,
                "missing": missing,
                "extra": extra,
                "placeholder_mismatches": mismatches,
            }
        )

    return {
        "base_count": len(base_msg_keys),
        "base_entries": len(base_entries),
        "locales": locales,
        "errors": all_errors,
    }


def locales_out_of_parity(report: dict[str, object]) -> list[dict[str, object]]:
    out: list[dict[str, object]] = []
    for loc in report["locales"]:  # type: ignore[union-attr]
        if loc["missing"] or loc["placeholder_mismatches"]:
            out.append(loc)
    return out


def render_parity_issue_markdown(report: dict[str, object]) -> str:
    """Render a concise GitHub tracking issue body listing out-of-parity locales."""
    base_count = report["base_count"]
    out = locales_out_of_parity(report)
    lines = [
        PARITY_ISSUE_MARKER,
        "Automated translation parity tracker updated whenever `assets/locales/` changes on `main`.",
        "",
        f"Base locale (`en-US`) currently has **{base_count}** message keys.",
        "",
        "| Locale | Coverage | Missing keys | Placeholder mismatches |",
        "|---|---:|---:|---:|",
    ]
    for loc in out:
        m_list = loc["missing"]
        p_list = loc["placeholder_mismatches"]
        lines.append(
            f"| `{loc['tag']}` | {loc['matched']}/{loc['total']} ({loc['pct']}%) | {len(m_list)} | {len(p_list)} |"
        )
    lines.append("")
    for loc in out:
        missing = loc["missing"]
        mismatches = loc["placeholder_mismatches"]
        if not missing and not mismatches:
            continue
        lines.append(f"<details><summary><code>{loc['tag']}</code> ({len(missing)} missing)</summary>")
        lines.append("")
        if missing:
            lines.append("**Missing keys:**")
            for k in missing:
                lines.append(f"- `{k}`")
        if mismatches:
            lines.append("")
            lines.append("**Placeholder mismatches:**")
            for k in mismatches:
                lines.append(f"- `{k}`")
        lines.append("")
        lines.append("</details>")
        lines.append("")
    lines.extend(
        [
            "### How to update",
            "1. Add translations to `assets/locales/<tag>/main.ftl` matching `assets/locales/en-US/main.ftl`.",
            "2. Run `python .github/scripts/i18n_check.py --strict` locally to confirm `100%` parity.",
            "3. This issue updates automatically on `main` and closes once every locale reaches `100%`.",
        ]
    )
    return "\n".join(lines) + "\n"


class I18nCheckTests(unittest.TestCase):
    def test_multiline_select_expression_extracts_selector_and_branch_vars(self) -> None:
        sample = (
            "updates-summary = { $count ->\n"
            "    [one] One update ready for { $app }\n"
            "   *[other] { $count } updates ready for { $app }\n"
            "    }\n"
            "escaped-literal = { \"$not_a_var\" } and { $real_var }\n"
        )
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp) / "main.ftl"
            p.write_text(sample, encoding="utf-8")
            entries, errors = parse_ftl_file(p)
        self.assertEqual(errors, [])
        self.assertEqual(entries["updates-summary"], {"count", "app"})
        self.assertEqual(entries["escaped-literal"], {"real_var"})

    def test_unclosed_select_block_reports_error(self) -> None:
        sample = (
            "broken-key = { $count ->\n"
            "    [one] One item\n"
            "next-key = Valid\n"
        )
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp) / "main.ftl"
            p.write_text(sample, encoding="utf-8")
            _, errors = parse_ftl_file(p)
        self.assertTrue(any("unclosed Fluent '{'" in e for e in errors))

    def test_extract_added_locales_from_paths(self) -> None:
        paths = [
            "assets/locales/ru-RU/main.ftl",
            "assets/locales/zh-TW/main.ftl",
            "assets/locales/ru-RU/main.ftl",
            "assets/locales/en-US/main.ftl",
            "assets/locales/nested/bad/main.ftl",
            "assets/locales/notes.txt",
        ]
        self.assertEqual(extract_added_locales_from_paths(paths), ["ru-RU", "zh-TW"])

    def test_parity_report_and_markdown_rendering(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "en-US").mkdir()
            (root / "es-ES").mkdir()
            (root / "de-DE").mkdir()
            (root / "en-US" / "main.ftl").write_text(
                "hello = Hello { $name }\nbye = Bye\n", encoding="utf-8"
            )
            (root / "es-ES" / "main.ftl").write_text(
                "hello = Hola { $name }\n", encoding="utf-8"
            )
            (root / "de-DE" / "main.ftl").write_text(
                "hello = Hallo { $name }\nbye = Tschüss\n", encoding="utf-8"
            )
            report = compute_parity_report(root)
            out = locales_out_of_parity(report)
            self.assertEqual(len(out), 1)
            self.assertEqual(out[0]["tag"], "es-ES")
            self.assertEqual(out[0]["missing"], ["bye"])
            md = render_parity_issue_markdown(report)
            self.assertIn(PARITY_ISSUE_MARKER, md)
            self.assertIn("`es-ES`", md)
            self.assertIn("`bye`", md)
            self.assertNotIn("`de-DE`", md)


def main() -> int:
    configure_utf8_streams()
    if len(sys.argv) >= 2 and sys.argv[1] == "test":
        suite = unittest.defaultTestLoader.loadTestsFromTestCase(I18nCheckTests)
        res = unittest.TextTestRunner(verbosity=2).run(suite)
        return 0 if res.wasSuccessful() else 1

    parser = argparse.ArgumentParser(description="Validate Altair Fluent locale files")
    parser.add_argument("--locales-dir", default="assets/locales")
    parser.add_argument("--strict", action="store_true", help="Fail on syntax or variable errors")
    parser.add_argument(
        "--report-markdown",
        default="",
        help="Write a Markdown parity report to this path when any locale is missing keys",
    )
    args = parser.parse_args()

    root = Path(args.locales_dir)
    try:
        report = compute_parity_report(root)
    except FileNotFoundError as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        return 1

    all_errors: list[str] = report["errors"]  # type: ignore[assignment]
    print(f"Base locale en-US: {report['base_count']} message keys ({report['base_entries']} total entries)")
    for loc in report["locales"]:  # type: ignore[union-attr]
        print(f"  - {loc['tag']}: {loc['matched']}/{loc['total']} keys ({loc['pct']}%)")

    if args.report_markdown:
        out_path = Path(args.report_markdown)
        if locales_out_of_parity(report):
            out_path.write_text(render_parity_issue_markdown(report), encoding="utf-8")
        elif out_path.exists():
            out_path.unlink()

    added_locales = detect_new_locale_dirs()
    added_set = set(added_locales)
    out = locales_out_of_parity(report)
    if out:
        summary = ", ".join(f"{loc['tag']} ({loc['pct']}%)" for loc in out)
        print(
            "::notice title=i18n parity::"
            f"Locale(s) missing new en-US keys: {summary}. Missing keys fall back to en-US "
            "and are tracked automatically on main by i18n-parity-issue.yml."
        )
        incomplete_new = [
            f"{loc['tag']} ({loc['pct']}%)" for loc in out if loc["tag"] in added_set
        ]
        if incomplete_new:
            print(
                "::warning title=New locale incomplete::"
                f"Newly added locale(s) below 100%: {', '.join(incomplete_new)}."
            )
    if added_locales:
        tags = ", ".join(added_locales)
        print(
            "::notice title=Catalog localization reminder::"
            f"New locale(s) added ({tags}). Consider also adding matching [*.i18n.<tag>] entries "
            "in dcryptoniun/altair-catalog (catalog/categories.toml, catalog/discover_collections.toml, "
            "and catalog/starter_packs.toml)."
        )

    if all_errors:
        for err in all_errors:
            print(f"ERROR: {err}", file=sys.stderr)
        if args.strict:
            return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
