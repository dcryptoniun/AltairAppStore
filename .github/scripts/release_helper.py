#!/usr/bin/env python3
"""Release metadata, version-change detection, and CHANGELOG validation for Altair App Store."""

from __future__ import annotations

import argparse
import datetime
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

try:
    import tomllib
except ModuleNotFoundError:  # pragma: no cover
    tomllib = None  # type: ignore[assignment]

SEMVER_RE = re.compile(r"^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$")
WORKSPACE_SECTION_RE = re.compile(
    r"^\[workspace\.package\]\s*$([\s\S]*?)(?=^\[|\Z)",
    re.MULTILINE,
)
VERSION_LINE_RE = re.compile(r'^\s*version\s*=\s*["\']([^"\']+)["\']', re.MULTILINE)
CHANGELOG_HEADING_RE = re.compile(
    r"^## \[(Unreleased|\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)\](?: - (\d{4}-\d{2}-\d{2}))?\s*$",
    re.MULTILINE,
)


def extract_workspace_version(cargo_toml: str) -> str:
    """Extracts `[workspace.package].version` from Cargo.toml and validates SemVer."""
    version: str | None = None
    if tomllib is not None:
        try:
            parsed = tomllib.loads(cargo_toml)
        except Exception as exc:
            raise ValueError(f"Failed to parse Cargo.toml: {exc}") from exc
        raw = parsed.get("workspace", {}).get("package", {}).get("version")
        if isinstance(raw, str):
            version = raw.strip()
    else:
        section_match = WORKSPACE_SECTION_RE.search(cargo_toml)
        if section_match:
            ver_match = VERSION_LINE_RE.search(section_match.group(1))
            if ver_match:
                version = ver_match.group(1).strip()

    if not version:
        raise ValueError("Could not find [workspace.package].version in Cargo.toml")
    if not SEMVER_RE.match(version):
        raise ValueError(f"Invalid SemVer workspace version: '{version}'")
    return version


def validate_changelog(changelog: str, expected_released_version: str | None = None) -> list[str]:
    """Validates Keep a Changelog structure and returns list of errors (empty if valid)."""
    errors: list[str] = []
    if not changelog.strip():
        return ["CHANGELOG.md is empty"]

    matches = list(CHANGELOG_HEADING_RE.finditer(changelog))
    if not matches:
        return ["CHANGELOG.md has no valid '## [Unreleased]' or '## [X.Y.Z] - YYYY-MM-DD' headings"]

    if matches[0].group(1) != "Unreleased":
        errors.append("The first section heading in CHANGELOG.md must be '## [Unreleased]'")

    seen: set[str] = set()
    for m in matches:
        label = m.group(1)
        date_str = m.group(2)
        if label in seen:
            errors.append(f"Duplicate CHANGELOG.md heading for '[{label}]'")
        seen.add(label)
        if label != "Unreleased":
            if not date_str:
                errors.append(f"Released section '## [{label}]' must include a date ('## [{label}] - YYYY-MM-DD')")
            else:
                try:
                    datetime.date.fromisoformat(date_str)
                except ValueError:
                    errors.append(f"Released section '## [{label}]' has invalid calendar date '{date_str}'")

    if expected_released_version is not None:
        if expected_released_version not in seen:
            errors.append(
                f"CHANGELOG.md is missing a section for released version '## [{expected_released_version}] - YYYY-MM-DD'"
            )
        else:
            notes = extract_release_notes(changelog, expected_released_version)
            if not notes.strip():
                errors.append(
                    f"CHANGELOG.md section '## [{expected_released_version}]' must contain release notes"
                )

    return errors


def extract_release_notes(changelog: str, version: str) -> str:
    """Extracts the markdown body under `## [<version>]` up to the next `## [` heading or link defs."""
    matches = list(CHANGELOG_HEADING_RE.finditer(changelog))
    for idx, m in enumerate(matches):
        if m.group(1) == version:
            start = m.end()
            end = matches[idx + 1].start() if idx + 1 < len(matches) else len(changelog)
            body = changelog[start:end]
            cleaned_lines = [
                line
                for line in body.splitlines()
                if not re.match(r"^\[[^\]]+\]:\s*https?://", line.strip())
            ]
            return "\n".join(cleaned_lines).strip()
    raise ValueError(f"Version '{version}' not found in CHANGELOG.md")


def github_changelog_anchor(version: str, date_str: str | None) -> str:
    """Computes the GitHub markdown heading anchor for `## [X.Y.Z] - YYYY-MM-DD`."""
    raw = f"[{version}] - {date_str}" if date_str else f"[{version}]"
    lowered = raw.lower()
    cleaned = re.sub(r"[^a-z0-9\s-]", "", lowered)
    return cleaned.replace(" ", "-")


def _compact_bullet_line(line: str) -> str:
    """Compacts a top-level changelog bullet by dropping file-path lists and long nested prose."""
    # Strip trailing parenthetical file lists like ` (`crates/foo.rs`, `bar.rs`)` inside `**Title (...):**`
    compacted = re.sub(
        r"(\*\*[^*]+?)\s*\(`[^)]*`\)\s*(:?\*\*)",
        r"\1\2",
        line,
        count=1,
    ).rstrip()
    # Replace dangling colon on bold-only parent bullets whose details lived in sub-bullets
    compacted = re.sub(r":\*\*\s*$", "**", compacted)
    # Keep fallback release notes scannable when a single bullet holds a long paragraph
    bold_match = re.match(r"^([-*]\s+\*\*[^*]+?):?\*\*\s*(.+)$", compacted)
    if bold_match and len(bold_match.group(2)) > 140:
        return f"{bold_match.group(1)}**"
    return compacted


def _extract_subsections(notes: str) -> list[tuple[str, list[str]]]:
    """Splits a release body into ordered `(heading, lines)` tuples keyed by `### <heading>`."""
    sections: list[tuple[str, list[str]]] = []
    current_heading = ""
    current_lines: list[str] = []
    for line in notes.splitlines():
        m = re.match(r"^###\s+(.+?)\s*$", line)
        if m:
            if current_heading or current_lines:
                sections.append((current_heading, current_lines))
            current_heading = m.group(1)
            current_lines = []
        else:
            current_lines.append(line)
    if current_heading or current_lines:
        sections.append((current_heading, current_lines))
    return sections


def format_compact_release_notes(
    changelog: str,
    version: str,
    repo: str = "dcryptoniun/AltairAppStore",
) -> str:
    """Produces concise GitHub Release notes (Highlights or top-level bullets) with full CHANGELOG links."""
    matches = list(CHANGELOG_HEADING_RE.finditer(changelog))
    target_idx = next((i for i, m in enumerate(matches) if m.group(1) == version), None)
    if target_idx is None:
        raise ValueError(f"Version '{version}' not found in CHANGELOG.md")

    target_match = matches[target_idx]
    date_str = target_match.group(2)
    prev_version = (
        matches[target_idx + 1].group(1)
        if target_idx + 1 < len(matches) and matches[target_idx + 1].group(1) != "Unreleased"
        else None
    )

    full_notes = extract_release_notes(changelog, version)
    subsections = _extract_subsections(full_notes)
    by_lower = {title.lower(): lines for title, lines in subsections if title}

    parts: list[str] = []
    if "highlights" in by_lower:
        highlights_body = "\n".join(by_lower["highlights"]).strip()
        if highlights_body:
            parts.append(f"### Highlights\n{highlights_body}")
        if "contributors" in by_lower:
            contrib_body = "\n".join(by_lower["contributors"]).strip()
            if contrib_body:
                parts.append(f"### Contributors\n{contrib_body}")
    else:
        for title, lines in subsections:
            top_bullets = [
                _compact_bullet_line(ln)
                for ln in lines
                if re.match(r"^[-*]\s+", ln)
            ]
            if not top_bullets:
                continue
            if title:
                parts.append(f"### {title}\n" + "\n".join(top_bullets))
            else:
                parts.append("\n".join(top_bullets))

    tag = f"v{version}"
    anchor = github_changelog_anchor(version, date_str)
    links = [
        f"[Full Changelog (`CHANGELOG.md`)](https://github.com/{repo}/blob/{tag}/CHANGELOG.md#{anchor})"
    ]
    if prev_version:
        links.append(
            f"[Compare `v{prev_version}...{tag}`](https://github.com/{repo}/compare/v{prev_version}...{tag})"
        )
    parts.append(" · ".join(links))
    return "\n\n".join(parts).strip()


def validate_installer_script(iss_text: str) -> list[str]:
    """Validates required preprocessor macros and metadata in `altair-setup.iss`."""
    required_macros = [
        "AppVersion",
        "NumericVersion",
        "SourceExe",
        "OutputDir",
        "OutputBaseFilename",
    ]
    errors = [
        f"packaging/windows/altair-setup.iss missing '{tok}'"
        for tok in required_macros
        if tok not in iss_text
    ]
    if not re.search(r"^\s*SetupArchitecture\s*=\s*x64\b", iss_text, re.MULTILINE):
        errors.append("packaging/windows/altair-setup.iss missing 'SetupArchitecture=x64'")
    if not re.search(r"^\s*PrivilegesRequired\s*=\s*lowest\b", iss_text, re.MULTILINE):
        errors.append("packaging/windows/altair-setup.iss missing 'PrivilegesRequired=lowest'")
    if not re.search(r"^\s*PrivilegesRequiredOverridesAllowed\s*=\s*dialog\b", iss_text, re.MULTILINE):
        errors.append("packaging/windows/altair-setup.iss missing 'PrivilegesRequiredOverridesAllowed=dialog'")
    return errors


def parse_sha256sums(sums_text: str) -> dict[str, str]:
    """Parses SHA256SUMS.txt lines (`<hash> [*]<filename>`) into `{filename: lowercase_sha256}`."""
    digests: dict[str, str] = {}
    for raw_line in sums_text.splitlines():
        line = raw_line.lstrip("\ufeff").strip()
        if not line:
            continue
        match = re.match(r"^([a-fA-F0-9]{64})\s+\*?(.+)$", line)
        if not match:
            raise ValueError(f"Unrecognized SHA256SUMS.txt line: '{line}'")
        name = Path(match.group(2).strip()).name
        digests[name] = match.group(1).lower()
    if not digests:
        raise ValueError("SHA256SUMS.txt contains no SHA-256 entries")
    return digests


def _replace_yaml_scalar(text: str, key: str, value: str, *, required: bool = True) -> str:
    pattern = re.compile(rf"^(\s*{re.escape(key)}:\s*).*$", re.MULTILINE)
    updated, count = pattern.subn(rf"\g<1>{value}", text)
    if required and count == 0:
        raise ValueError(f"Expected YAML key '{key}:' not found")
    return updated


def _update_winget_installer_yaml(
    text: str, version: str, setup_sha256: str, portable_sha256: str
) -> str:
    tag = f"v{version}"
    setup_url = (
        f"https://github.com/dcryptoniun/AltairAppStore/releases/download/"
        f"{tag}/altair-{tag}-windows-x64-setup.exe"
    )
    portable_url = (
        f"https://github.com/dcryptoniun/AltairAppStore/releases/download/"
        f"{tag}/altair-{tag}-windows-x64-portable.zip"
    )
    setup_sha = setup_sha256.upper()
    portable_sha = portable_sha256.upper()

    out_lines: list[str] = []
    current_kind: str | None = None
    updated_urls = 0
    updated_shas = 0

    for line in text.splitlines():
        pkg_match = re.match(r"^(\s*PackageVersion:\s*).*$", line)
        if pkg_match:
            out_lines.append(f"{pkg_match.group(1)}{version}")
            continue

        disp_match = re.match(r"^(\s*DisplayVersion:\s*).*$", line)
        if disp_match:
            out_lines.append(f"{disp_match.group(1)}{version}")
            continue

        url_match = re.match(r"^(\s*InstallerUrl:\s*)(.+)$", line)
        if url_match:
            raw_url = url_match.group(2).strip()
            if raw_url.endswith("-setup.exe"):
                current_kind = "setup"
                out_lines.append(f"{url_match.group(1)}{setup_url}")
                updated_urls += 1
            elif raw_url.endswith("-portable.zip"):
                current_kind = "portable"
                out_lines.append(f"{url_match.group(1)}{portable_url}")
                updated_urls += 1
            else:
                raise ValueError(f"Unexpected WinGet InstallerUrl: '{raw_url}'")
            continue

        sha_match = re.match(r"^(\s*InstallerSha256:\s*).*$", line)
        if sha_match:
            if current_kind == "setup":
                out_lines.append(f"{sha_match.group(1)}{setup_sha}")
            elif current_kind == "portable":
                out_lines.append(f"{sha_match.group(1)}{portable_sha}")
            else:
                raise ValueError("Found InstallerSha256 before a recognized InstallerUrl")
            updated_shas += 1
            continue

        out_lines.append(line)

    if updated_urls < 2 or updated_shas != updated_urls:
        raise ValueError(
            f"WinGet installer manifest mismatch (urls={updated_urls}, shas={updated_shas})"
        )
    return "\n".join(out_lines) + "\n"


def update_packaging_manifests(
    version: str,
    setup_sha256: str,
    portable_sha256: str,
    winget_dir: Path,
    scoop_manifest: Path,
    choco_dir: Path | None = None,
) -> list[Path]:
    """Updates WinGet, Scoop, and optional Chocolatey packaging manifests for the given release version & SHA-256 digests."""
    if not SEMVER_RE.match(version):
        raise ValueError(f"Invalid SemVer version: '{version}'")
    for label, digest in (("setup", setup_sha256), ("portable", portable_sha256)):
        if not re.match(r"^[a-fA-F0-9]{64}$", digest):
            raise ValueError(f"Invalid {label} SHA-256 digest: '{digest}'")

    tag = f"v{version}"
    updated_files: list[Path] = []

    version_yaml = winget_dir / "Mayank.Altair.yaml"
    new_version_yaml = _replace_yaml_scalar(
        version_yaml.read_text(encoding="utf-8-sig"), "PackageVersion", version
    )
    version_yaml.write_text(new_version_yaml.rstrip() + "\n", encoding="utf-8")
    updated_files.append(version_yaml)

    locale_yaml = winget_dir / "Mayank.Altair.locale.en-US.yaml"
    locale_text = locale_yaml.read_text(encoding="utf-8-sig")
    locale_text = _replace_yaml_scalar(locale_text, "PackageVersion", version)
    locale_text = _replace_yaml_scalar(
        locale_text,
        "ReleaseNotesUrl",
        f"https://github.com/dcryptoniun/AltairAppStore/releases/tag/{tag}",
    )
    locale_yaml.write_text(locale_text.rstrip() + "\n", encoding="utf-8")
    updated_files.append(locale_yaml)

    installer_yaml = winget_dir / "Mayank.Altair.installer.yaml"
    new_installer_yaml = _update_winget_installer_yaml(
        installer_yaml.read_text(encoding="utf-8-sig"),
        version,
        setup_sha256,
        portable_sha256,
    )
    installer_yaml.write_text(new_installer_yaml, encoding="utf-8")
    updated_files.append(installer_yaml)

    scoop_data = json.loads(scoop_manifest.read_text(encoding="utf-8-sig"))
    scoop_data["version"] = version
    arch64 = scoop_data.setdefault("architecture", {}).setdefault("64bit", {})
    arch64["url"] = (
        f"https://github.com/dcryptoniun/AltairAppStore/releases/download/"
        f"{tag}/altair-{tag}-windows-x64-portable.zip"
    )
    arch64["hash"] = portable_sha256.lower()
    scoop_manifest.write_text(json.dumps(scoop_data, indent=2) + "\n", encoding="utf-8")
    updated_files.append(scoop_manifest)

    if choco_dir is not None and choco_dir.exists():
        nuspec_path = choco_dir / "altair-app-store.nuspec"
        if nuspec_path.exists():
            nuspec_text = nuspec_path.read_text(encoding="utf-8-sig")
            nuspec_text, ver_count = re.subn(
                r"(<version>)[^<]+(</version>)",
                rf"\g<1>{version}\g<2>",
                nuspec_text,
                count=1,
            )
            if ver_count != 1:
                raise ValueError(f"Expected <version> element in {nuspec_path}")
            nuspec_text, notes_count = re.subn(
                r"(<releaseNotes>)[^<]+(</releaseNotes>)",
                rf"\g<1>https://github.com/dcryptoniun/AltairAppStore/releases/tag/{tag}\g<2>",
                nuspec_text,
                count=1,
            )
            if notes_count != 1:
                raise ValueError(f"Expected <releaseNotes> element in {nuspec_path}")
            nuspec_path.write_text(nuspec_text, encoding="utf-8")
            updated_files.append(nuspec_path)

        install_ps1 = choco_dir / "tools" / "chocolateyInstall.ps1"
        if install_ps1.exists():
            ps1_text = install_ps1.read_text(encoding="utf-8-sig")
            ps1_text, v_count = re.subn(
                r"^(\$version\s*=\s*')[^']+(')",
                rf"\g<1>{version}\g<2>",
                ps1_text,
                count=1,
                flags=re.MULTILINE,
            )
            if v_count != 1:
                raise ValueError(f"Expected $version assignment in {install_ps1}")
            ps1_text, c_count = re.subn(
                r"^(\$checksum64\s*=\s*')[^']+(')",
                rf"\g<1>{setup_sha256.lower()}\g<2>",
                ps1_text,
                count=1,
                flags=re.MULTILINE,
            )
            if c_count != 1:
                raise ValueError(f"Expected $checksum64 assignment in {install_ps1}")
            install_ps1.write_text(ps1_text, encoding="utf-8")
            updated_files.append(install_ps1)

    return updated_files


def write_github_output(values: dict[str, str]) -> None:
    """Writes key=value pairs to GITHUB_OUTPUT if running inside GitHub Actions."""
    output_path = os.environ.get("GITHUB_OUTPUT")
    if not output_path:
        return
    with open(output_path, "a", encoding="utf-8") as fh:
        for key, val in values.items():
            if "\n" in val:
                import secrets as _secrets

                delimiter = f"ALTAIR_EOF_{_secrets.token_hex(16)}"
                while delimiter in val:
                    delimiter = f"ALTAIR_EOF_{_secrets.token_hex(16)}"
                fh.write(f"{key}<<{delimiter}\n{val}\n{delimiter}\n")
            else:
                fh.write(f"{key}={val}\n")


CONVENTIONAL_SUBJECT_RE = re.compile(
    r"^(?P<kind>[a-zA-Z]+)(?:\((?P<scope>[^)]+)\))?(?P<breaking>!)?:\s*(?P<desc>.+)$"
)
PR_SUFFIX_RE = re.compile(r"\s*\(#(\d+)\)\s*$")
NOREPLY_EMAIL_RE = re.compile(r"^(?:\d+\+)?([A-Za-z0-9-]+)@users\.noreply\.github\.com$", re.IGNORECASE)
COAUTHOR_RE = re.compile(r"^Co-authored-by:\s*(.+?)\s*<([^>]+)>\s*$", re.IGNORECASE | re.MULTILINE)
IDEA_BY_RE = re.compile(r"\bidea\s+by\s+@([A-Za-z0-9](?:[A-Za-z0-9-]{0,37}[A-Za-z0-9])?)\b", re.IGNORECASE)
BOT_PATTERNS = ("[bot]", "dependabot", "github-actions", "renovate")
SECTION_ORDER = ("Added", "Changed", "Fixed", "Removed", "Security")


def _is_bot_identity(name: str, email: str = "") -> bool:
    combined = f"{name} {email}".lower()
    return any(p in combined for p in BOT_PATTERNS)


def resolve_contributor_handle(name: str, email: str) -> str | None:
    """Returns a GitHub `@handle` from noreply emails, else display name; returns None for bots."""
    clean_name = name.strip()
    clean_email = email.strip()
    if _is_bot_identity(clean_name, clean_email):
        return None
    m = NOREPLY_EMAIL_RE.match(clean_email)
    if m:
        return f"@{m.group(1)}"
    return clean_name or None


def classify_commit_section(subject: str, include_internal: bool = False) -> tuple[str, str] | None:
    """Maps a Conventional Commit subject into `(Keep-a-Changelog section, formatted bullet)`."""
    text = subject.strip()
    if not text or text.startswith("Merge "):
        return None
    m = CONVENTIONAL_SUBJECT_RE.match(text)
    if not m:
        return ("Changed", text) if include_internal else None
    kind = m.group("kind").lower()
    scope = (m.group("scope") or "").strip()
    breaking = bool(m.group("breaking"))
    desc = m.group("desc").strip()
    if scope.lower() == "release" or (kind == "chore" and "release" in desc.lower() and "bump" in desc.lower()):
        return None
    section: str | None
    if kind in {"feat", "feature", "add"}:
        section = "Added"
    elif kind in {"fix", "bugfix"}:
        section = "Fixed"
    elif kind in {"sec", "security"}:
        section = "Security"
    elif kind in {"remove", "revert"}:
        section = "Removed"
    elif kind in {"perf", "refactor", "i18n", "l10n", "style", "change"}:
        section = "Changed"
    elif kind == "chore" and scope.lower() in {"i18n", "l10n", "locales"}:
        section = "Changed"
    elif kind in {"docs", "chore", "ci", "build", "test"}:
        section = "Changed" if include_internal else None
    else:
        section = "Changed" if include_internal else None
    if section is None:
        return None
    prefix = "**Breaking:** " if breaking else ""
    if scope:
        return section, f"{prefix}**{scope}:** {desc}"
    return section, f"{prefix}{desc}"


def build_draft_release_section(
    commits: list[dict[str, str]],
    version: str,
    date_str: str,
    repo: str = "dcryptoniun/AltairAppStore",
    include_internal: bool = False,
) -> str:
    """Builds a Keep a Changelog draft section with grouped bullets, PR links, and Contributors."""
    if not SEMVER_RE.match(version.strip()):
        raise ValueError(f"Invalid SemVer version: '{version}'")
    grouped: dict[str, list[str]] = {sec: [] for sec in SECTION_ORDER}
    seen_bullets: set[str] = set()
    contributors: list[str] = []
    seen_contributors: set[str] = set()
    idea_credits: list[str] = []
    seen_ideas: set[str] = set()

    def add_contributor(handle: str | None) -> None:
        if not handle:
            return
        key = handle.lower()
        if key not in seen_contributors:
            seen_contributors.add(key)
            contributors.append(handle)

    for c in commits:
        subject = str(c.get("subject") or "").strip()
        body = str(c.get("body") or "")
        author_name = str(c.get("author_name") or "")
        author_email = str(c.get("author_email") or "")
        pr_match = PR_SUFFIX_RE.search(subject)
        pr_num = pr_match.group(1) if pr_match else None
        clean_subject = PR_SUFFIX_RE.sub("", subject).strip()
        classified = classify_commit_section(clean_subject, include_internal=include_internal)
        if classified is not None:
            section, bullet_text = classified
            if pr_num:
                bullet_text = f"{bullet_text} ([#{pr_num}](https://github.com/{repo}/pull/{pr_num}))"
            norm_key = bullet_text.lower()
            if norm_key not in seen_bullets:
                seen_bullets.add(norm_key)
                grouped[section].append(f"- {bullet_text}")
            add_contributor(resolve_contributor_handle(author_name, author_email))
            for co_name, co_email in COAUTHOR_RE.findall(body):
                add_contributor(resolve_contributor_handle(co_name, co_email))
            for idea_user in IDEA_BY_RE.findall(f"{subject}\n{body}"):
                handle = f"@{idea_user}"
                if handle.lower() not in seen_ideas:
                    seen_ideas.add(handle.lower())
                    idea_credits.append(handle)

    lines = [
        f"## [{version.strip()}] - {date_str}",
        "",
        "### Highlights",
        "<!-- Summarize the top 2-5 user-facing changes before releasing -->",
        "",
    ]
    if contributors or idea_credits:
        lines.append("### Contributors")
        for handle in contributors:
            lines.append(f"- {handle}")
        for handle in idea_credits:
            if handle.lower() not in seen_contributors:
                lines.append(f"- {handle} (idea)")
        lines.append("")

    for sec in SECTION_ORDER:
        items = grouped[sec]
        if items:
            lines.append(f"### {sec}")
            lines.extend(items)
            lines.append("")

    return "\n".join(lines).rstrip() + "\n"


def read_git_commits(since_ref: str | None = None, repo_root: Path | None = None) -> tuple[str | None, list[dict[str, str]]]:
    """Reads commit metadata since `since_ref` (or the latest `v*` tag when omitted)."""
    cwd = str(repo_root) if repo_root else None
    resolved_since = since_ref
    if not resolved_since:
        tag_proc = subprocess.run(
            ["git", "describe", "--tags", "--abbrev=0", "--match", "v*"],
            cwd=cwd,
            text=True,
            capture_output=True,
            check=False,
        )
        if tag_proc.returncode == 0:
            resolved_since = tag_proc.stdout.strip() or None
    rev_range = f"{resolved_since}..HEAD" if resolved_since else "HEAD"
    sep_field = "\x1f"
    sep_rec = "\x1e"
    fmt = f"%s{sep_field}%b{sep_field}%an{sep_field}%ae{sep_rec}"
    log_proc = subprocess.run(
        ["git", "log", "--no-merges", f"--format={fmt}", rev_range],
        cwd=cwd,
        text=True,
        capture_output=True,
        check=True,
    )
    commits: list[dict[str, str]] = []
    for rec in log_proc.stdout.split(sep_rec):
        rec = rec.strip("\r\n")
        if not rec:
            continue
        parts = rec.split(sep_field)
        if len(parts) < 4:
            continue
        commits.append(
            {
                "subject": parts[0].strip(),
                "body": parts[1],
                "author_name": parts[2].strip(),
                "author_email": parts[3].strip(),
            }
        )
    return resolved_since, commits


def configure_utf8_streams() -> None:
    """Reconfigures stdout/stderr to UTF-8 so Unicode release notes never crash on Windows cp1252."""
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            try:
                stream.reconfigure(encoding="utf-8", errors="replace")
            except OSError:
                pass


def main() -> int:
    configure_utf8_streams()
    parser = argparse.ArgumentParser(description="Altair release & changelog helper")
    sub = parser.add_subparsers(dest="cmd", required=True)

    p_check = sub.add_parser("check", help="Validate Cargo.toml version and CHANGELOG.md")
    p_check.add_argument("--cargo", default="Cargo.toml")
    p_check.add_argument("--changelog", default="CHANGELOG.md")
    p_check.add_argument("--installer", default="packaging/windows/altair-setup.iss")
    p_check.add_argument("--require-version-section", action="store_true")

    p_notes = sub.add_parser("notes", help="Extract release notes for current Cargo.toml version")
    p_notes.add_argument("--cargo", default="Cargo.toml")
    p_notes.add_argument("--changelog", default="CHANGELOG.md")
    p_notes.add_argument("--out", default=None)
    p_notes.add_argument(
        "--compact",
        action="store_true",
        help="Output concise Highlights or top-level bullets with links to the full CHANGELOG.md",
    )
    p_notes.add_argument(
        "--repo",
        default="dcryptoniun/AltairAppStore",
        help="GitHub owner/repo used for --compact changelog and compare links",
    )
    p_notes.add_argument(
        "--if-present",
        action="store_true",
        help="Exit 0 cleanly if the current Cargo.toml version has no CHANGELOG.md section yet",
    )

    p_changed = sub.add_parser("version-changed", help="Compare old vs new Cargo.toml versions")
    p_changed.add_argument("--old-cargo", required=True)
    p_changed.add_argument("--new-cargo", default="Cargo.toml")

    p_manifests = sub.add_parser(
        "update-manifests",
        help="Populate WinGet & Scoop manifests from a release SHA256SUMS.txt file",
    )
    p_manifests.add_argument("--version", default=None, help="Release SemVer (defaults to Cargo.toml)")
    p_manifests.add_argument("--cargo", default="Cargo.toml")
    p_manifests.add_argument("--sums", required=True, help="Path to SHA256SUMS.txt")
    p_manifests.add_argument("--winget-dir", default="packaging/winget")
    p_manifests.add_argument("--scoop-manifest", default="packaging/scoop/altair.json")
    p_manifests.add_argument("--choco-dir", default="packaging/chocolatey/altair-app-store")

    p_draft = sub.add_parser(
        "draft",
        help="Draft a Keep a Changelog section and Contributors list from git commits since the last v* tag",
    )
    p_draft.add_argument("--version", required=True, help="Target release SemVer (e.g. 0.8.0)")
    p_draft.add_argument("--since", default=None, help="Git ref/tag to start from (defaults to latest v* tag)")
    p_draft.add_argument(
        "--date",
        default=datetime.date.today().isoformat(),
        help="Release date YYYY-MM-DD (defaults to today)",
    )
    p_draft.add_argument("--repo", default="dcryptoniun/AltairAppStore")
    p_draft.add_argument("--include-internal", action="store_true", help="Include chore/ci/docs/test commits")
    p_draft.add_argument("--out", default=None, help="Optional output file path")

    sub.add_parser("test", help="Run internal unit tests")

    args = parser.parse_args()

    if args.cmd == "test":
        suite = unittest.defaultTestLoader.loadTestsFromTestCase(ReleaseHelperTests)
        result = unittest.TextTestRunner(verbosity=2).run(suite)
        return 0 if result.wasSuccessful() else 1

    try:
        if args.cmd == "check":
            version = extract_workspace_version(Path(args.cargo).read_text(encoding="utf-8-sig"))
            changelog_text = Path(args.changelog).read_text(encoding="utf-8-sig")
            expected = version if args.require_version_section else None
            errors = validate_changelog(changelog_text, expected_released_version=expected)
            installer_path = Path(args.installer)
            if not installer_path.exists():
                errors.append(f"Missing Windows installer script: {installer_path}")
            else:
                errors.extend(validate_installer_script(installer_path.read_text(encoding="utf-8-sig")))
            if errors:
                for err in errors:
                    print(f"ERROR: {err}", file=sys.stderr)
                return 1
            print(f"OK: Cargo.toml version {version} and CHANGELOG.md are valid.")
            return 0

        if args.cmd == "notes":
            version = extract_workspace_version(Path(args.cargo).read_text(encoding="utf-8-sig"))
            changelog_text = Path(args.changelog).read_text(encoding="utf-8-sig")
            try:
                notes = (
                    format_compact_release_notes(changelog_text, version, repo=args.repo)
                    if args.compact
                    else extract_release_notes(changelog_text, version)
                )
            except ValueError:
                if args.if_present:
                    print(f"INFO: No CHANGELOG.md section found for version {version}; skipping notes extraction.")
                    return 0
                raise
            if args.out:
                Path(args.out).write_text(notes + "\n", encoding="utf-8")
            write_github_output({"version": version, "tag": f"v{version}", "notes": notes})
            print(notes)
            return 0

        if args.cmd == "version-changed":
            old_text = Path(args.old_cargo).read_text(encoding="utf-8-sig")
            new_text = Path(args.new_cargo).read_text(encoding="utf-8-sig")
            old_ver = extract_workspace_version(old_text)
            new_ver = extract_workspace_version(new_text)
            changed = old_ver != new_ver
            write_github_output(
                {
                    "old_version": old_ver,
                    "new_version": new_ver,
                    "changed": "true" if changed else "false",
                    "tag": f"v{new_ver}",
                }
            )
            print(f"old={old_ver} new={new_ver} changed={changed}")
            return 0

        if args.cmd == "update-manifests":
            version = (
                args.version.strip()
                if args.version
                else extract_workspace_version(Path(args.cargo).read_text(encoding="utf-8-sig"))
            )
            digests = parse_sha256sums(Path(args.sums).read_text(encoding="utf-8-sig"))
            setup_name = f"altair-v{version}-windows-x64-setup.exe"
            portable_name = f"altair-v{version}-windows-x64-portable.zip"
            if setup_name not in digests:
                raise ValueError(f"Missing setup installer digest for '{setup_name}' in {args.sums}")
            if portable_name not in digests:
                raise ValueError(f"Missing portable archive digest for '{portable_name}' in {args.sums}")
            modified = update_packaging_manifests(
                version=version,
                setup_sha256=digests[setup_name],
                portable_sha256=digests[portable_name],
                winget_dir=Path(args.winget_dir),
                scoop_manifest=Path(args.scoop_manifest),
                choco_dir=Path(args.choco_dir),
            )
            for path in modified:
                print(f"Updated {path}")
            return 0

        if args.cmd == "draft":
            datetime.date.fromisoformat(args.date)
            since_ref, commits = read_git_commits(since_ref=args.since)
            draft = build_draft_release_section(
                commits=commits,
                version=args.version,
                date_str=args.date,
                repo=args.repo,
                include_internal=args.include_internal,
            )
            if args.out:
                Path(args.out).write_text(draft, encoding="utf-8")
            print(f"<!-- Draft generated from {since_ref or 'start'}..HEAD ({len(commits)} commits) -->", file=sys.stderr)
            print(draft, end="")
            return 0
    except (OSError, ValueError, subprocess.CalledProcessError) as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        return 1

    return 1


class ReleaseHelperTests(unittest.TestCase):
    def test_extract_workspace_version(self) -> None:
        sample = '[workspace]\nmembers = []\n\n[workspace.package]\nversion = "0.2.1"\nedition = "2024"\n'
        self.assertEqual(extract_workspace_version(sample), "0.2.1")

    def test_extract_workspace_version_does_not_leak_across_sections(self) -> None:
        sample = '[workspace.package]\nedition = "2024"\n\n[workspace.dependencies]\nserde = { version = "1.0.0" }\n'
        with self.assertRaises(ValueError):
            extract_workspace_version(sample)

    def test_validate_changelog_unreleased_and_release(self) -> None:
        sample = (
            "# Changelog\n\n"
            "## [Unreleased]\n\n"
            "## [0.1.0] - 2026-11-30\n\n"
            "### Added\n- Initial release.\n\n"
            "[Unreleased]: https://example.com/compare/v0.1.0...HEAD\n"
        )
        self.assertEqual(validate_changelog(sample), [])
        self.assertEqual(validate_changelog(sample, "0.1.0"), [])
        self.assertIn("Initial release.", extract_release_notes(sample, "0.1.0"))
        self.assertNotIn("[Unreleased]:", extract_release_notes(sample, "0.1.0"))

    def test_validate_changelog_rejects_invalid_calendar_date(self) -> None:
        sample = "# Changelog\n\n## [Unreleased]\n\n## [0.1.0] - 2026-13-45\n\n### Added\n- Bad date.\n"
        errs = validate_changelog(sample)
        self.assertTrue(any("invalid calendar date" in e for e in errs))

    def test_missing_release_section_fails(self) -> None:
        sample = "# Changelog\n\n## [Unreleased]\n\n### Added\n- Work in progress\n"
        errs = validate_changelog(sample, "0.2.0")
        self.assertTrue(any("0.2.0" in e for e in errs))

    def test_validate_installer_script(self) -> None:
        sample = (
            "AppVersion\nNumericVersion\nSourceExe\nOutputDir\n"
            "OutputBaseFilename\nSetupArchitecture = x64\nPrivilegesRequired = lowest\n"
            "PrivilegesRequiredOverridesAllowed = dialog\n"
        )
        self.assertEqual(validate_installer_script(sample), [])
        self.assertTrue(validate_installer_script("AppVersion"))

    def test_notes_handles_unicode_under_cp1252_stdout(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            tmp_dir = Path(tmp)
            cargo_path = tmp_dir / "Cargo.toml"
            changelog_path = tmp_dir / "CHANGELOG.md"
            out_path = tmp_dir / "dist_notes.md"
            cargo_path.write_text(
                '[workspace.package]\nversion = "0.4.1"\nedition = "2024"\n',
                encoding="utf-8",
            )
            changelog_path.write_text(
                "# Changelog\n\n## [Unreleased]\n\n## [0.4.1] - 2026-12-07\n\n"
                "### Added\n- Settings → Updates & Guards — v1 • 🚀\n",
                encoding="utf-8",
            )
            env = os.environ.copy()
            env["PYTHONIOENCODING"] = "cp1252"
            env["PYTHONUTF8"] = "0"
            proc = subprocess.run(
                [
                    sys.executable,
                    str(Path(__file__).resolve()),
                    "notes",
                    "--cargo",
                    str(cargo_path),
                    "--changelog",
                    str(changelog_path),
                    "--out",
                    str(out_path),
                ],
                env=env,
                capture_output=True,
                check=False,
            )
            self.assertEqual(
                proc.returncode,
                0,
                msg=f"notes failed under cp1252 stdout: {proc.stderr.decode('utf-8', errors='replace')}",
            )
            written = out_path.read_text(encoding="utf-8")
            self.assertIn("Settings → Updates & Guards", written)

    def test_workspace_notes_under_cp1252_if_present(self) -> None:
        repo_root = Path(__file__).resolve().parents[2]
        cargo_path = repo_root / "Cargo.toml"
        changelog_path = repo_root / "CHANGELOG.md"
        if not cargo_path.exists() or not changelog_path.exists():
            return
        env = os.environ.copy()
        env["PYTHONIOENCODING"] = "cp1252"
        env["PYTHONUTF8"] = "0"
        proc = subprocess.run(
            [
                sys.executable,
                str(Path(__file__).resolve()),
                "notes",
                "--if-present",
                "--cargo",
                str(cargo_path),
                "--changelog",
                str(changelog_path),
            ],
            env=env,
            capture_output=True,
            check=False,
        )
        self.assertEqual(
            proc.returncode,
            0,
            msg=f"workspace notes failed under cp1252 stdout: {proc.stderr.decode('utf-8', errors='replace')}",
        )

    def test_parse_sha256sums_and_update_manifests(self) -> None:
        setup_sha = "a" * 64
        portable_sha = "b" * 64
        sums_text = (
            f"\ufeff{setup_sha}  altair-v0.6.0-windows-x64-setup.exe\r\n"
            f"{portable_sha} *altair-v0.6.0-windows-x64-portable.zip\r\n"
        )
        digests = parse_sha256sums(sums_text)
        self.assertEqual(digests["altair-v0.6.0-windows-x64-setup.exe"], setup_sha)
        self.assertEqual(digests["altair-v0.6.0-windows-x64-portable.zip"], portable_sha)

        repo_root = Path(__file__).resolve().parents[2]
        src_winget = repo_root / "packaging" / "winget"
        src_scoop = repo_root / "packaging" / "scoop" / "altair.json"
        src_choco = repo_root / "packaging" / "chocolatey" / "altair-app-store"
        if not src_winget.exists() or not src_scoop.exists():
            return

        with tempfile.TemporaryDirectory() as tmp:
            tmp_root = Path(tmp)
            dst_winget = tmp_root / "winget"
            shutil.copytree(src_winget, dst_winget)
            dst_scoop = tmp_root / "altair.json"
            shutil.copy2(src_scoop, dst_scoop)
            dst_choco = tmp_root / "altair-app-store" if src_choco.exists() else None
            if dst_choco is not None:
                shutil.copytree(src_choco, dst_choco)

            update_packaging_manifests(
                version="0.6.0",
                setup_sha256=setup_sha,
                portable_sha256=portable_sha,
                winget_dir=dst_winget,
                scoop_manifest=dst_scoop,
                choco_dir=dst_choco,
            )

            version_text = (dst_winget / "Mayank.Altair.yaml").read_text(encoding="utf-8")
            locale_text = (dst_winget / "Mayank.Altair.locale.en-US.yaml").read_text(encoding="utf-8")
            installer_text = (dst_winget / "Mayank.Altair.installer.yaml").read_text(encoding="utf-8")
            scoop_data = json.loads(dst_scoop.read_text(encoding="utf-8"))

            self.assertIn("PackageVersion: 0.6.0", version_text)
            self.assertIn("PackageVersion: 0.6.0", locale_text)
            self.assertIn("releases/tag/v0.6.0", locale_text)
            self.assertIn("altair-v0.6.0-windows-x64-setup.exe", installer_text)
            self.assertIn("altair-v0.6.0-windows-x64-portable.zip", installer_text)
            self.assertEqual(installer_text.count(f"InstallerSha256: {setup_sha.upper()}"), 2)
            self.assertEqual(installer_text.count(f"InstallerSha256: {portable_sha.upper()}"), 1)
            self.assertEqual(scoop_data["version"], "0.6.0")
            self.assertEqual(scoop_data["architecture"]["64bit"]["hash"], portable_sha)
            self.assertEqual(
                scoop_data["autoupdate"]["architecture"]["64bit"]["url"],
                "https://github.com/dcryptoniun/AltairAppStore/releases/download/v$version/altair-v$version-windows-x64-portable.zip",
            )
            if dst_choco is not None:
                nuspec_text = (dst_choco / "altair-app-store.nuspec").read_text(encoding="utf-8")
                ps1_text = (dst_choco / "tools" / "chocolateyInstall.ps1").read_text(encoding="utf-8")
                self.assertIn("<version>0.6.0</version>", nuspec_text)
                self.assertIn("releases/tag/v0.6.0</releaseNotes>", nuspec_text)
                self.assertIn("$version      = '0.6.0'", ps1_text)
                self.assertIn(f"$checksum64   = '{setup_sha}'", ps1_text)

    def test_compact_release_notes_highlights_and_fallback(self) -> None:
        self.assertEqual(github_changelog_anchor("0.7.0", "2026-12-23"), "070---2026-12-23")

        with_highlights = (
            "# Changelog\n\n"
            "## [Unreleased]\n\n"
            "## [0.7.1] - 2026-12-28\n\n"
            "### Highlights\n"
            "- Added Ukrainian (`uk-UA`) localization by @VoronUA1 (#77).\n\n"
            "### Contributors\n"
            "- @VoronUA1\n\n"
            "### Added\n"
            "- **Long Detail (`src/foo.rs`):** Verbose note.\n"
            "  - Deep sub-bullet.\n\n"
            "## [0.7.0] - 2026-12-23\n\n"
            "### Added\n- Older release.\n"
        )
        compact_hl = format_compact_release_notes(with_highlights, "0.7.1", repo="o/r")
        self.assertIn("### Highlights", compact_hl)
        self.assertIn("@VoronUA1", compact_hl)
        self.assertIn("### Contributors", compact_hl)
        self.assertNotIn("Deep sub-bullet", compact_hl)
        self.assertIn("https://github.com/o/r/blob/v0.7.1/CHANGELOG.md#071---2026-12-28", compact_hl)
        self.assertIn("https://github.com/o/r/compare/v0.7.0...v0.7.1", compact_hl)

        without_highlights = (
            "# Changelog\n\n"
            "## [Unreleased]\n\n"
            "## [0.7.0] - 2026-12-23\n\n"
            "### Added\n"
            "- **Feature One (`a.rs`, `b.rs`):** Summary line.\n"
            "  - Nested technical detail.\n"
            "- **Feature Two:** Another summary.\n\n"
            "### Fixed\n"
            "- Fixed crash on exit.\n\n"
            "## [0.6.3] - 2026-12-18\n\n"
            "### Added\n- Prev.\n"
        )
        compact_fb = format_compact_release_notes(without_highlights, "0.7.0", repo="o/r")
        self.assertIn("### Added", compact_fb)
        self.assertIn("- **Feature One:** Summary line.", compact_fb)
        self.assertNotIn("`a.rs`, `b.rs`", compact_fb)
        self.assertNotIn("Nested technical detail", compact_fb)
        self.assertIn("### Fixed", compact_fb)
        self.assertIn("https://github.com/o/r/compare/v0.6.3...v0.7.0", compact_fb)

    def test_build_draft_release_section_groups_and_credits(self) -> None:
        commits = [
            {
                "subject": "feat(i18n): add Thai (th-TH) localization (#141)",
                "body": "Idea by @spark-user\nCo-authored-by: Helper <123+helper-dev@users.noreply.github.com>",
                "author_name": "Thakonkert",
                "author_email": "999+Thakonkert@users.noreply.github.com",
            },
            {
                "subject": "fix(browse): clear stale catalog results (#96)",
                "body": "",
                "author_name": "jeko",
                "author_email": "jekooo2814@users.noreply.github.com",
            },
            {
                "subject": "fix(browse): clear stale catalog results (#96)",
                "body": "",
                "author_name": "jeko",
                "author_email": "jekooo2814@users.noreply.github.com",
            },
            {
                "subject": "refactor(catalog): remove bundled assets/catalog (#145)",
                "body": "",
                "author_name": "dependabot[bot]",
                "author_email": "49699333+dependabot[bot]@users.noreply.github.com",
            },
            {
                "subject": "chore(ci): tweak workflow cache",
                "body": "",
                "author_name": "dcryptoniun",
                "author_email": "dcryptoniun@users.noreply.github.com",
            },
            {
                "subject": "chore(release): bump version to 0.8.0",
                "body": "",
                "author_name": "dcryptoniun",
                "author_email": "dcryptoniun@users.noreply.github.com",
            },
        ]
        draft = build_draft_release_section(commits, "0.8.0", "2026-12-30", repo="o/r")
        self.assertIn("## [0.8.0] - 2026-12-30", draft)
        self.assertIn("### Highlights", draft)
        self.assertIn("### Contributors", draft)
        self.assertIn("- @Thakonkert", draft)
        self.assertIn("- @helper-dev", draft)
        self.assertIn("- @jekooo2814", draft)
        self.assertIn("- @spark-user (idea)", draft)
        self.assertNotIn("dependabot", draft)
        self.assertIn("- **i18n:** add Thai (th-TH) localization ([#141](https://github.com/o/r/pull/141))", draft)
        self.assertEqual(draft.count("clear stale catalog results"), 1)
        self.assertIn("- **catalog:** remove bundled assets/catalog", draft)
        self.assertNotIn("tweak workflow cache", draft)
        self.assertNotIn("bump version", draft)

        draft_internal = build_draft_release_section(
            commits, "0.8.0", "2026-12-30", repo="o/r", include_internal=True
        )
        self.assertIn("tweak workflow cache", draft_internal)
        self.assertNotIn("bump version", draft_internal)


if __name__ == "__main__":
    raise SystemExit(main())