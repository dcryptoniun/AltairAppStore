#!/usr/bin/env python3
"""Canonical Altair contributor ranks, stamps, and cross-repo attribution helper.

Subcommands:
  comment   --repo owner/repo --pr <num> [--dry-run]
  aggregate --out <path/to/contributors.json>
  test
"""

from __future__ import annotations

import argparse
import json
import os
import re
import sys
import unittest
import urllib.error
import urllib.parse
import urllib.request
from collections import defaultdict
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

# Canonical Altair ecosystem repositories (scoop-bucket intentionally excluded).
ALT_REPOS: list[tuple[str, str]] = [
    ("app", "dcryptoniun/AltairAppStore"),
    ("catalog", "dcryptoniun/altair-catalog"),
    ("website", "dcryptoniun/altair-website"),
]

# Maintainers skip automated thank-you PR comments and appear first with a Maintainer pill.
MAINTAINERS: set[str] = {
    "dcryptoniun",
}

KNOWN_BOT_LOGINS: set[str] = {
    "dependabot",
    "dependabot-preview",
    "github-actions",
    "renovate",
    "codecov",
    "allcontributors",
    "snyk-bot",
    "pre-commit-ci",
    "stale",
    "mergify",
    "netlify",
    "vercel",
    "copilot",
    "copilot-swe-agent",
    "greenkeeper",
    "imgbot",
    "pyup-bot",
    "web-flow",
}

# Rank ladder ordered descending for lookup (based on merged non-bot PRs across all ALT_REPOS).
RANKS: list[tuple[int, str, str, str]] = [
    (50, "commander", "Commander", "#f43f5e"),
    (25, "pilot", "Pilot", "#f59e0b"),
    (10, "pathfinder", "Pathfinder", "#10b981"),
    (3, "navigator", "Navigator", "#6366f1"),
    (1, "stargazer", "Stargazer", "#38bdf8"),
]

# Canonical stamp registry (id, emoji, title, description).
STAMPS: list[tuple[str, str, str, str]] = [
    ("curator", "📦", "Curator", "Added a new curated app manifest"),
    ("supernova", "🌠", "Supernova", "Added 50+ new apps in a single merged PR"),
    ("catalog", "📋", "Catalog", "Improved an existing app, pack, or category"),
    ("polyglot", "🌐", "Polyglot", "Added or improved UI or catalog translations"),
    ("fixer", "🔧", "Fixer", "Fixed a bug in Altair"),
    ("builder", "⚙️", "Builder", "Shipped a new feature in Altair"),
    ("stylist", "🎨", "Stylist", "Worked on themes, UI polish, or the website"),
    ("engineer", "🏗️", "Engineer", "Worked on packaging, CI, scripts, or CLI"),
    ("scribe", "🧭", "Scribe", "Improved documentation"),
    ("spark", "💡", "Spark", "Credited for an idea built by someone else"),
]
STAMP_MAP: dict[str, tuple[str, str, str]] = {
    sid: (emoji, title, desc) for sid, emoji, title, desc in STAMPS
}
SUPERNOVA_APP_THRESHOLD = 50
RANK_BADGE_BASE_URL = "https://altair.gerstudio.com/ranks"
THANKS_MARKER = "<!-- altair-thanks -->"

IDEA_RE = re.compile(r"\bidea\s+by\s+@([A-Za-z0-9](?:[A-Za-z0-9-]{0,38}))\b", re.IGNORECASE)
FENCED_CODE_RE = re.compile(r"```.*?```|~~~.*?~~~", re.DOTALL)
INLINE_CODE_RE = re.compile(r"`[^`\n]+`")
PLACEHOLDER_LOGINS: set[str] = {
    "username",
    "user",
    "login",
    "handle",
    "someone",
    "example",
    "author",
    "contributor",
    "you",
    "your-username",
    "name",
}
SAFE_URL_RE = re.compile(r"^https://[^\s\x00-\x1f\x7f]+$")


def is_bot(login: str, account_type: str = "") -> bool:
    if account_type.strip().lower() == "bot":
        return True
    lower = login.strip().lower()
    if not lower or lower.endswith("[bot]") or lower.endswith("-bot"):
        return True
    return lower in KNOWN_BOT_LOGINS


def is_maintainer(login: str) -> bool:
    return login.strip().lower() in MAINTAINERS


def rank_for_prs(merged_prs: int) -> tuple[str, str] | None:
    for threshold, slug, title, _color in RANKS:
        if merged_prs >= threshold:
            return (slug, title)
    return None


def next_rank_for_prs(merged_prs: int) -> tuple[int, str] | None:
    for threshold, _slug, title, _color in reversed(RANKS):
        if merged_prs < threshold:
            return (threshold, title)
    return None


def extract_idea_credits(body: str | None) -> list[str]:
    if not body:
        return []
    # Strip fenced and inline code so doc examples like `Idea by @username` are ignored.
    cleaned = FENCED_CODE_RE.sub(" ", body)
    cleaned = INLINE_CODE_RE.sub(" ", cleaned)
    seen: set[str] = set()
    credits: list[str] = []
    for m in IDEA_RE.finditer(cleaned):
        login = m.group(1)
        lower = login.lower()
        if is_bot(lower) or lower in PLACEHOLDER_LOGINS or lower in seen:
            continue
        seen.add(lower)
        credits.append(login)
    return credits


SLUG_RE = re.compile(r"^[a-z0-9][a-z0-9_-]{0,127}$")


def extract_new_catalog_slugs(repo_full: str, files: list[dict[str, Any]]) -> list[str]:
    """Return newly added app slugs strictly for dcryptoniun/altair-catalog submission PRs."""
    if repo_full.strip().lower() != "dcryptoniun/altair-catalog":
        return []
    slugs: list[str] = []
    seen: set[str] = set()
    for f in files:
        filename = str(f.get("filename") or "")
        status = str(f.get("status") or "")
        if status != "added" or not filename.startswith("catalog/apps/") or not filename.endswith(".toml"):
            continue
        rel = filename[len("catalog/apps/") : -len(".toml")]
        slug = rel.strip().lower()
        if "/" in rel or "\\" in rel or not SLUG_RE.match(slug) or slug in seen:
            continue
        seen.add(slug)
        slugs.append(slug)
    return slugs


LOCALE_TAG_RE = re.compile(r"^[A-Za-z]{2,3}(?:-[A-Za-z0-9]{2,8})*$")


def extract_new_appstore_locales(repo_full: str, files: list[dict[str, Any]]) -> list[str]:
    """Return newly added locale tags strictly for dcryptoniun/AltairAppStore PRs."""
    if repo_full.strip().lower() != "dcryptoniun/altairappstore":
        return []
    locales: list[str] = []
    seen: set[str] = set()
    for f in files:
        filename = str(f.get("filename") or "")
        status = str(f.get("status") or "")
        if status != "added" or not filename.startswith("assets/locales/") or not filename.endswith("/main.ftl"):
            continue
        rel = filename[len("assets/locales/") : -len("/main.ftl")]
        if "/" in rel or "\\" in rel or rel.lower() == "en-us" or not LOCALE_TAG_RE.match(rel):
            continue
        if rel not in seen:
            seen.add(rel)
            locales.append(rel)
    return locales


def count_new_app_entries(files: list[dict[str, Any]]) -> int:
    """Count newly added app manifests in a PR (catalog/apps/*.toml or curated.toml [[apps]])."""
    total = 0
    for f in files:
        filename = str(f.get("filename") or "")
        status = str(f.get("status") or "")
        patch = str(f.get("patch") or "")
        if status == "added" and filename.startswith("catalog/apps/") and filename.endswith(".toml"):
            total += 1
        elif filename.endswith("curated.toml") and patch:
            total += sum(1 for line in patch.splitlines() if line.strip() == "+[[apps]]")
    return total


def infer_stamps(
    repo_full: str,
    title: str,
    labels: list[str],
    files: list[dict[str, Any]],
) -> set[str]:
    """Derive earned stamps deterministically from repo, PR title, labels, and changed files."""
    earned: set[str] = set()
    repo_lower = repo_full.lower()
    title_lower = title.strip().lower()
    label_set = {lbl.strip().lower() for lbl in labels}
    filenames = [str(f.get("filename") or "") for f in files]

    # New vs modified catalog apps
    new_apps = count_new_app_entries(files)
    if new_apps > 0:
        earned.add("curator")
    if new_apps >= SUPERNOVA_APP_THRESHOLD:
        earned.add("supernova")

    if any(
        (fn.startswith("catalog/apps/") and str(f.get("status") or "") != "added")
        or fn in {
            "catalog/categories.toml",
            "catalog/discover_collections.toml",
            "catalog/starter_packs.toml",
            "assets/catalog/categories.toml",
            "assets/catalog/discover_collections.toml",
            "assets/catalog/starter_packs.toml",
        }
        or (fn.endswith("curated.toml") and new_apps == 0)
        for f, fn in zip(files, filenames)
    ):
        earned.add("catalog")

    # Localization / translations
    if (
        any(
            fn.startswith("assets/locales/") or fn.endswith(".ftl")
            for fn in filenames
        )
        or any(lbl in label_set for lbl in ("i18n", "localization", "translation", "translations"))
        or re.match(r"^(feat|fix|chore|docs)\((i18n|locales?|l10n|translation)\)", title_lower)
    ):
        earned.add("polyglot")

    # Bug fixes vs features (only for code repos or explicit labels)
    if (
        any(lbl in label_set for lbl in ("bug", "fix", "bugfix"))
        or re.match(r"^fix(\([^)]*\))?!?:", title_lower)
    ):
        earned.add("fixer")

    if (
        any(lbl in label_set for lbl in ("enhancement", "feature", "feat"))
        or re.match(r"^feat(\([^)]*\))?!?:", title_lower)
    ):
        # Avoid giving Builder purely for localization/catalog PRs unless it also touches src/crates
        touches_code = any(
            fn.startswith(("crates/", "api/")) and fn.endswith((".rs", ".js", ".ts"))
            for fn in filenames
        )
        if touches_code or repo_lower.endswith("/altairappstore") and "polyglot" not in earned and "curator" not in earned:
            earned.add("builder")

    # Themes, UI polish, or website
    if (
        repo_lower.endswith("/altair-website")
        or any(fn.startswith("assets/themes/") for fn in filenames)
        or any(lbl in label_set for lbl in ("theme", "ui", "website", "design"))
    ):
        earned.add("stylist")

    # Packaging, CI, scripts, CLI
    if (
        any(
            fn.startswith((".github/", "packaging/", "scripts/", "crates/altair-app/src/cli"))
            for fn in filenames
        )
        or any(lbl in label_set for lbl in ("ci", "packaging", "cli", "infrastructure"))
    ):
        earned.add("engineer")

    # Documentation
    if (
        any(
            fn.endswith(".md") or fn.startswith("docs/")
            for fn in filenames
        )
        or any(lbl in label_set for lbl in ("documentation", "docs"))
        or re.match(r"^docs(\([^)]*\))?!?:", title_lower)
    ):
        earned.add("scribe")

    return earned


def gh_get_json(url: str, token: str | None = None) -> Any:
    headers = {
        "Accept": "application/vnd.github+json",
        "User-Agent": "AltairContributorStamps/1.0",
        "X-GitHub-Api-Version": "2022-11-28",
    }
    if token:
        headers["Authorization"] = f"Bearer {token}"
    req = urllib.request.Request(url, headers=headers)
    with urllib.request.urlopen(req, timeout=20) as resp:
        return json.loads(resp.read().decode("utf-8"))


def gh_get_paginated(base_url: str, token: str | None = None, max_pages: int = 10) -> list[dict[str, Any]]:
    sep = "&" if "?" in base_url else "?"
    items: list[dict[str, Any]] = []
    for page in range(1, max_pages + 1):
        url = f"{base_url}{sep}per_page=100&page={page}"
        batch = gh_get_json(url, token=token)
        if not isinstance(batch, list) or not batch:
            break
        items.extend(batch)
        if len(batch) < 100:
            break
    return items


def safe_https(url: str, prefix: str = "https://") -> str:
    u = url.strip()
    if u.startswith(prefix) and len(u) > len(prefix) and SAFE_URL_RE.match(u):
        return u
    return ""


def fetch_pr_files(repo_full: str, pr_number: int, token: str | None) -> list[dict[str, Any]]:
    return gh_get_paginated(
        f"https://api.github.com/repos/{repo_full}/pulls/{pr_number}/files",
        token=token,
        max_pages=5,
    )


def fetch_merged_prs(repo_full: str, token: str | None) -> list[dict[str, Any]]:
    pulls = gh_get_paginated(
        f"https://api.github.com/repos/{repo_full}/pulls?state=closed&sort=updated&direction=desc",
        token=token,
        max_pages=5,
    )
    return [p for p in pulls if p.get("merged_at")]


def format_stamp_line(stamp_id: str) -> str:
    emoji, title, desc = STAMP_MAP[stamp_id]
    return f"| {emoji} **{title}** | {desc} |"


def build_thanks_comment(
    author: str,
    pr_number: int,
    repo_full: str,
    merged_prs_total: int,
    pr_stamps: set[str],
    idea_credits: list[str],
    new_app_slugs: list[str] | None = None,
    new_locales: list[str] | None = None,
) -> str:
    rank_info = rank_for_prs(merged_prs_total)
    lines = [THANKS_MARKER, f"### Thank you for contributing to Altair, @{author}! 🚀", ""]
    if rank_info is not None:
        slug, title = rank_info
        lines.append(
            f"![{title} badge]({RANK_BADGE_BASE_URL}/{slug}.svg)"
        )
        lines.append("")
        next_info = next_rank_for_prs(merged_prs_total)
        pr_word = "merged PR" if merged_prs_total == 1 else "merged PRs"
        if next_info:
            nxt_threshold, nxt_title = next_info
            remaining = nxt_threshold - merged_prs_total
            lines.append(
                f"You're now a **{title}** with **{merged_prs_total} {pr_word}** across Altair "
                f"({remaining} more to reach **{nxt_title}**)."
            )
        else:
            lines.append(
                f"You've reached the top rank, **{title}**, with **{merged_prs_total} {pr_word}** across Altair! 🌟"
            )
        lines.append("")

    if pr_stamps:
        ordered = [sid for sid, *_ in STAMPS if sid in pr_stamps]
        lines.append("**Stamps earned in this PR:**")
        lines.append("")
        lines.append("| Stamp | Earned for |")
        lines.append("| --- | --- |")
        for sid in ordered:
            lines.append(format_stamp_line(sid))
        lines.append("")

    if idea_credits:
        mentions = ", ".join(f"@{u}" for u in idea_credits)
        lines.append(f"💡 **Spark stamp awarded to:** {mentions} for the idea!")
        lines.append("")

    if new_app_slugs and repo_full.strip().lower() == "dcryptoniun/altair-catalog":
        primary = new_app_slugs[0]
        extra = len(new_app_slugs) - 1
        app_url = f"https://altair.gerstudio.com/apps/{primary}?launch=1"
        more_note = (
            f" (and **{extra}** more — replace `{primary}` with any submitted slug)"
            if extra > 0
            else ""
        )
        lines.extend([
            "<details>",
            "<summary><strong>Optional: Add an Altair badge to your README</strong></summary>",
            "",
            f"Once the next nightly catalog publish completes, your app will be live at `https://altair.gerstudio.com/apps/{primary}`{more_note}.",
            "",
            "**Large button badge (`54px`):**",
            "",
            f"[![Install with Altair](https://altair.gerstudio.com/badges/install-indigo-lg.svg)]({app_url})",
            "",
            "```markdown",
            f"[![Install with Altair](https://altair.gerstudio.com/badges/install-indigo-lg.svg)]({app_url})",
            "```",
            "",
            "**Compact badge (`20px`):**",
            "",
            f"[![Listed on Altair](https://altair.gerstudio.com/badge.svg)]({app_url})",
            "",
            "```markdown",
            f"[![Listed on Altair](https://altair.gerstudio.com/badge.svg)]({app_url})",
            "```",
            "",
            "Customize colors (`sky`, `indigo`, `emerald`, `slate`, `violet`, `amber`, `rose`), sizes (`compact`, `medium`, `large`), and formats (Markdown, HTML, RST, AsciiDoc, BBCode) at [altair.gerstudio.com/docs#badges](https://altair.gerstudio.com/docs#badges).",
            "",
            "</details>",
            "",
        ])

    if new_locales and repo_full.strip().lower() == "dcryptoniun/altairappstore":
        tags_label = ", ".join(f"`{tag}`" for tag in new_locales)
        lines.extend([
            "<details>",
            f"<summary><strong>Optional: Translate catalog categories &amp; packs for {tags_label}</strong></summary>",
            "",
            "Category, Discover collection, and Starter Pack translations live in [`dcryptoniun/altair-catalog`](https://github.com/dcryptoniun/altair-catalog):",
            "",
            "- `catalog/categories.toml` (`[categories.i18n.<tag>]`: `display_name`, `short_name`, `description`)",
            "- `catalog/discover_collections.toml` (`[collections.i18n.<tag>]`: `title`, `subtitle`)",
            "- `catalog/starter_packs.toml` (`[packs.i18n.<tag>]`: `name`, `tagline`, `description`)",
            "",
            "Validate with `python3 scripts/build_catalog.py --check` — catalog translations also earn the 🌐 **Polyglot** stamp!",
            "",
            "</details>",
            "",
        ])

    lines.append(
        f"<sub>PR #{pr_number} in `{repo_full}` · "
        "[Altair Ranks & Stamps](https://github.com/dcryptoniun/AltairAppStore/blob/main/CONTRIBUTING.md#contributor-ranks--stamps)</sub>"
    )
    return "\n".join(lines) + "\n"


def aggregate_contributors(token: str | None = None) -> dict[str, Any]:
    people: dict[str, dict[str, Any]] = {}

    def ensure_person(login: str, html_url: str = "", avatar_url: str = "") -> dict[str, Any]:
        key = login.strip().lower()
        if key not in people:
            people[key] = {
                "login": login.strip(),
                "html_url": safe_https(html_url, "https://github.com/")
                or f"https://github.com/{urllib.parse.quote(login.strip())}",
                "avatar_url": safe_https(avatar_url, "https://"),
                "contributions": 0,
                "merged_prs": 0,
                "repos": set(),
                "stamps": set(),
                "is_maintainer": is_maintainer(login),
            }
        entry = people[key]
        if not entry["avatar_url"] and avatar_url:
            entry["avatar_url"] = safe_https(avatar_url, "https://")
        return entry

    for short_key, repo_full in ALT_REPOS:
        # 1. Commit contributors endpoint (captures direct pushes & co-authored commits).
        try:
            contribs = gh_get_paginated(
                f"https://api.github.com/repos/{repo_full}/contributors",
                token=token,
                max_pages=5,
            )
            for c in contribs:
                login = str(c.get("login") or "")
                acct_type = str(c.get("type") or "")
                if is_bot(login, acct_type):
                    continue
                entry = ensure_person(
                    login,
                    html_url=str(c.get("html_url") or ""),
                    avatar_url=str(c.get("avatar_url") or ""),
                )
                entry["contributions"] += int(c.get("contributions") or 0)
                entry["repos"].add(short_key)
        except urllib.error.URLError as exc:
            print(f"::warning::Failed fetching contributors for {repo_full}: {exc}", file=sys.stderr)

        # 2. Merged PRs (counts PR-based ranks, stamps, and Idea by @login Spark credits).
        try:
            merged_prs = fetch_merged_prs(repo_full, token=token)
        except urllib.error.URLError as exc:
            print(f"::warning::Failed fetching merged PRs for {repo_full}: {exc}", file=sys.stderr)
            continue

        for pr in merged_prs:
            user = pr.get("user") or {}
            login = str(user.get("login") or "")
            acct_type = str(user.get("type") or "")
            if is_bot(login, acct_type):
                continue
            author = ensure_person(
                login,
                html_url=str(user.get("html_url") or ""),
                avatar_url=str(user.get("avatar_url") or ""),
            )
            author["merged_prs"] += 1
            author["repos"].add(short_key)

            # Skip heavy per-file requests for maintainer PRs (keep API calls minimal).
            pr_num = int(pr.get("number") or 0)
            labels = [str(lbl.get("name") or "") for lbl in (pr.get("labels") or [])]
            if not is_maintainer(login) and pr_num > 0:
                try:
                    files = fetch_pr_files(repo_full, pr_num, token=token)
                except urllib.error.URLError:
                    files = []
                stamps = infer_stamps(repo_full, str(pr.get("title") or ""), labels, files)
                author["stamps"].update(stamps)
            elif is_maintainer(login):
                author["stamps"].update(
                    infer_stamps(repo_full, str(pr.get("title") or ""), labels, [])
                )

            # Idea credits (Spark stamp, does not increment merged_prs/rank).
            for idea_login in extract_idea_credits(pr.get("body")):
                if is_bot(idea_login):
                    continue
                credited = ensure_person(idea_login)
                credited["stamps"].add("spark")

    repo_order = {k: i for i, (k, _) in enumerate(ALT_REPOS)}
    stamp_order = {sid: i for i, (sid, *_) in enumerate(STAMPS)}

    out_list: list[dict[str, Any]] = []
    for entry in people.values():
        merged_count = entry["merged_prs"]
        rank_info = rank_for_prs(merged_count)
        out_list.append(
            {
                "login": entry["login"],
                "html_url": entry["html_url"],
                "avatar_url": entry["avatar_url"],
                "contributions": entry["contributions"],
                "merged_prs": merged_count,
                "repos": sorted(entry["repos"], key=lambda r: repo_order.get(r, 99)),
                "rank": rank_info[0] if rank_info else None,
                "stamps": sorted(entry["stamps"], key=lambda s: stamp_order.get(s, 99)),
                "is_maintainer": entry["is_maintainer"],
            }
        )

    # Maintainers appear first, then ranked by merged_prs desc, contributions desc, login asc.
    out_list.sort(
        key=lambda p: (
            0 if p["is_maintainer"] else 1,
            -p["merged_prs"],
            -p["contributions"],
            p["login"].lower(),
        )
    )

    return {
        "schema_version": 1,
        "generated_at": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "repos": [full for _, full in ALT_REPOS],
        "contributors": out_list,
    }


def cmd_comment(args: argparse.Namespace) -> int:
    token = os.environ.get("GH_TOKEN") or os.environ.get("GITHUB_TOKEN") or None
    pr = gh_get_json(
        f"https://api.github.com/repos/{args.repo}/pulls/{args.pr}",
        token=token,
    )
    if not pr.get("merged"):
        return 0
    user = pr.get("user") or {}
    author = str(user.get("login") or "")
    acct_type = str(user.get("type") or "")
    if is_bot(author, acct_type) or is_maintainer(author):
        return 0

    files = fetch_pr_files(args.repo, args.pr, token=token)
    labels = [str(lbl.get("name") or "") for lbl in (pr.get("labels") or [])]
    pr_stamps = infer_stamps(args.repo, str(pr.get("title") or ""), labels, files)
    idea_credits = extract_idea_credits(pr.get("body"))
    new_app_slugs = extract_new_catalog_slugs(args.repo, files)
    new_locales = extract_new_appstore_locales(args.repo, files)

    # Count author's total merged PRs across all ALT_REPOS
    total_merged = 0
    for _short, repo_full in ALT_REPOS:
        try:
            pulls = fetch_merged_prs(repo_full, token=token)
            total_merged += sum(
                1
                for p in pulls
                if str((p.get("user") or {}).get("login") or "").lower() == author.lower()
            )
        except urllib.error.URLError:
            if repo_full.lower() == args.repo.lower():
                total_merged = max(total_merged, 1)
    if total_merged == 0:
        total_merged = 1

    print(
        build_thanks_comment(
            author=author,
            pr_number=args.pr,
            repo_full=args.repo,
            merged_prs_total=total_merged,
            pr_stamps=pr_stamps,
            idea_credits=idea_credits,
            new_app_slugs=new_app_slugs,
            new_locales=new_locales,
        ),
        end="",
    )
    return 0


def cmd_aggregate(args: argparse.Namespace) -> int:
    token = os.environ.get("GH_TOKEN") or os.environ.get("GITHUB_TOKEN") or None
    payload = aggregate_contributors(token=token)
    out_path = Path(args.out)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(json.dumps(payload, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"Wrote {len(payload['contributors'])} contributors -> {out_path}")
    return 0


class ContributorStampsTests(unittest.TestCase):
    def test_bot_and_maintainer_detection(self) -> None:
        self.assertTrue(is_bot("dependabot[bot]", "Bot"))
        self.assertTrue(is_bot("github-actions[bot]", "User"))
        self.assertTrue(is_bot("custom-bot", "User"))
        self.assertTrue(is_bot("web-flow", "User"))
        self.assertFalse(is_bot("VoronUA1", "User"))
        self.assertFalse(is_bot("BlueSkyID666", "User"))
        self.assertTrue(is_maintainer("dcryptoniun"))
        self.assertTrue(is_maintainer("DCryptoniun"))
        self.assertFalse(is_maintainer("VoronUA1"))

    def test_rank_ladder(self) -> None:
        self.assertIsNone(rank_for_prs(0))
        self.assertEqual(rank_for_prs(1), ("stargazer", "Stargazer"))
        self.assertEqual(rank_for_prs(3), ("navigator", "Navigator"))
        self.assertEqual(rank_for_prs(10), ("pathfinder", "Pathfinder"))
        self.assertEqual(rank_for_prs(25), ("pilot", "Pilot"))
        self.assertEqual(rank_for_prs(50), ("commander", "Commander"))
        self.assertEqual(rank_for_prs(99), ("commander", "Commander"))
        self.assertEqual(next_rank_for_prs(1), (3, "Navigator"))
        self.assertIsNone(next_rank_for_prs(50))

    def test_supernova_50_plus_apps(self) -> None:
        files_small = [
            {"filename": f"catalog/apps/app-{i}.toml", "status": "added"}
            for i in range(10)
        ]
        s_small = infer_stamps("dcryptoniun/altair-catalog", "feat: add 10 apps", [], files_small)
        self.assertIn("curator", s_small)
        self.assertNotIn("supernova", s_small)

        files_big = [
            {"filename": f"catalog/apps/app-{i}.toml", "status": "added"}
            for i in range(50)
        ]
        s_big = infer_stamps("dcryptoniun/altair-catalog", "feat: add 50 apps", [], files_big)
        self.assertIn("curator", s_big)
        self.assertIn("supernova", s_big)

    def test_polyglot_and_idea_credits(self) -> None:
        stamps = infer_stamps(
            "dcryptoniun/AltairAppStore",
            "feat(i18n): add Ukrainian localization",
            [],
            [{"filename": "assets/locales/uk-UA/main.ftl", "status": "added"}],
        )
        self.assertIn("polyglot", stamps)
        self.assertNotIn("builder", stamps)

        credits = extract_idea_credits(
            "Idea by @alice\n"
            "Also idea by @ALICE and idea by @dependabot[bot] and @bob\n"
            "Doc example `Idea by @username` and `Idea by @quoted-user`\n"
            "```\nIdea by @fenced-user\n```\n"
            "Idea by @username and idea by @handle"
        )
        self.assertEqual(credits, ["alice"])

        # Real users are credited even when near inline code.
        self.assertEqual(extract_idea_credits("(`spark`) Idea by @carol-dev!"), ["carol-dev"])

    def test_website_and_docs_stamps(self) -> None:
        stamps = infer_stamps(
            "dcryptoniun/altair-website",
            "docs(web): sync v0.7.1",
            [],
            [{"filename": "crates/web/src/pages/docs.rs", "status": "modified"}],
        )
        self.assertIn("stylist", stamps)
        self.assertIn("scribe", stamps)

    def test_comment_markdown_format(self) -> None:
        md = build_thanks_comment(
            author="VoronUA1",
            pr_number=77,
            repo_full="dcryptoniun/AltairAppStore",
            merged_prs_total=1,
            pr_stamps={"polyglot"},
            idea_credits=["helper-user"],
        )
        self.assertTrue(md.startswith(THANKS_MARKER))
        self.assertIn("Stargazer badge", md)
        self.assertIn("Polyglot", md)
        self.assertIn("@helper-user", md)
        self.assertNotIn("Add an Altair badge", md)

    def test_catalog_submission_badge_snippet(self) -> None:
        files_added = [
            {"filename": "catalog/apps/my-app.toml", "status": "added"},
            {"filename": "catalog/apps/existing.toml", "status": "modified"},
            {"filename": "catalog/apps/nested/bad.toml", "status": "added"},
        ]
        # Only new top-level manifests in dcryptoniun/altair-catalog match.
        self.assertEqual(
            extract_new_catalog_slugs("dcryptoniun/altair-catalog", files_added),
            ["my-app"],
        )
        self.assertEqual(
            extract_new_catalog_slugs("dcryptoniun/AltairAppStore", files_added),
            [],
        )
        self.assertEqual(
            extract_new_catalog_slugs(
                "dcryptoniun/altair-catalog",
                [{"filename": "catalog/apps/existing.toml", "status": "modified"}],
            ),
            [],
        )

        # Single new app submission includes optional badge section.
        single_md = build_thanks_comment(
            author="community-dev",
            pr_number=21,
            repo_full="dcryptoniun/altair-catalog",
            merged_prs_total=1,
            pr_stamps={"curator"},
            idea_credits=[],
            new_app_slugs=["my-app"],
        )
        self.assertIn("Optional: Add an Altair badge to your README", single_md)
        self.assertIn("https://altair.gerstudio.com/apps/my-app?launch=1", single_md)
        self.assertIn("install-indigo-lg.svg", single_md)
        self.assertNotIn("replace `my-app`", single_md)

        # Multi-app submission notes the extra count.
        multi_md = build_thanks_comment(
            author="community-dev",
            pr_number=22,
            repo_full="dcryptoniun/altair-catalog",
            merged_prs_total=2,
            pr_stamps={"curator"},
            idea_credits=[],
            new_app_slugs=["first-app", "second-app", "third-app"],
        )
        self.assertIn("and **2** more", multi_md)
        self.assertIn("replace `first-app`", multi_md)

        # Guard against passing slugs for non-catalog repos.
        other_md = build_thanks_comment(
            author="community-dev",
            pr_number=99,
            repo_full="dcryptoniun/altair-website",
            merged_prs_total=1,
            pr_stamps={"stylist"},
            idea_credits=[],
            new_app_slugs=["my-app"],
        )
        self.assertNotIn("Optional: Add an Altair badge", other_md)

    def test_appstore_locale_catalog_reminder(self) -> None:
        files_added = [
            {"filename": "assets/locales/ru-RU/main.ftl", "status": "added"},
            {"filename": "assets/locales/es-ES/main.ftl", "status": "modified"},
            {"filename": "assets/locales/en-US/main.ftl", "status": "added"},
            {"filename": "assets/locales/nested/bad/main.ftl", "status": "added"},
        ]
        self.assertEqual(
            extract_new_appstore_locales("dcryptoniun/AltairAppStore", files_added),
            ["ru-RU"],
        )
        self.assertEqual(
            extract_new_appstore_locales("dcryptoniun/altair-catalog", files_added),
            [],
        )
        md = build_thanks_comment(
            author="translator",
            pr_number=142,
            repo_full="dcryptoniun/AltairAppStore",
            merged_prs_total=1,
            pr_stamps={"polyglot"},
            idea_credits=[],
            new_locales=["it-IT", "zh-TW"],
        )
        self.assertIn("Optional: Translate catalog categories &amp; packs for `it-IT`, `zh-TW`", md)
        self.assertIn("dcryptoniun/altair-catalog", md)
        self.assertIn("catalog/categories.toml", md)

        other_repo_md = build_thanks_comment(
            author="translator",
            pr_number=10,
            repo_full="dcryptoniun/altair-website",
            merged_prs_total=1,
            pr_stamps={"polyglot"},
            idea_credits=[],
            new_locales=["it-IT"],
        )
        self.assertNotIn("Optional: Translate catalog categories", other_repo_md)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Altair contributor ranks & stamps CLI")
    sub = parser.add_subparsers(dest="command", required=True)

    p_comment = sub.add_parser("comment", help="Generate thank-you Markdown for a merged PR")
    p_comment.add_argument("--repo", required=True, help="owner/repo")
    p_comment.add_argument("--pr", required=True, type=int, help="PR number")

    p_agg = sub.add_parser("aggregate", help="Aggregate contributors across Altair repos to JSON")
    p_agg.add_argument("--out", required=True, help="Output JSON path")

    sub.add_parser("test", help="Run built-in unit tests")

    args = parser.parse_args(argv)
    if args.command == "comment":
        return cmd_comment(args)
    if args.command == "aggregate":
        return cmd_aggregate(args)
    if args.command == "test":
        suite = unittest.defaultTestLoader.loadTestsFromTestCase(ContributorStampsTests)
        result = unittest.TextTestRunner(verbosity=2).run(suite)
        return 0 if result.wasSuccessful() else 1
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
