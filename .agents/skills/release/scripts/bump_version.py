#!/usr/bin/env python3
"""Check or bump independent SDK and TUI versions in QQMusicApi-rs.

Usage:
  python3 .agents/skills/release/scripts/bump_version.py check
  python3 .agents/skills/release/scripts/bump_version.py sdk <X.Y.Z[-pre]> [--dry-run]
  python3 .agents/skills/release/scripts/bump_version.py tui <X.Y.Z[-pre]> [--dry-run]
"""

from __future__ import annotations

import argparse
import pathlib
import re
import subprocess
import sys

SEMVER_RE = re.compile(
    r"^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)"
    r"(?:-([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?"
    r"(?:\+([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?$"
)
SECTION_RE = re.compile(r"^\s*\[([^\]]+)\]\s*$")
PKG_VER_RE = re.compile(r'^(\s*version\s*=\s*")([^"]+)(".*)$')
WS_DEP_RE_TMPL = r'^(\s*{name}\s*=\s*\{{[^}}]*\bversion\s*=\s*")([^"]+)("[^}}]*\}}.*)$'
TUI_README_RE = re.compile(r'^(qqmusic-tui\s*=\s*\{\s*version\s*=\s*")([^"]+)(".*)$')


def repo_root() -> pathlib.Path:
    result = subprocess.run(
        ["git", "rev-parse", "--show-toplevel"],
        check=True,
        capture_output=True,
        text=True,
    )
    return pathlib.Path(result.stdout.strip())


def read_section_value(path: pathlib.Path, section: str, pattern: re.Pattern[str]) -> str:
    current = None
    for line in path.read_text(encoding="utf-8").splitlines():
        sec = SECTION_RE.match(line)
        if sec:
            current = sec.group(1).strip()
            continue
        if current == section:
            m = pattern.match(line)
            if m:
                return m.group(2)
    raise ValueError(f"Could not find expected version entry in [{section}] of {path}")


def replace_section_value(
    path: pathlib.Path,
    section: str,
    pattern: re.Pattern[str],
    new_version: str,
    dry_run: bool,
) -> tuple[str, str]:
    lines = path.read_text(encoding="utf-8").splitlines(keepends=True)
    current = None
    old_version = None
    updated = []
    for line in lines:
        sec = SECTION_RE.match(line)
        if sec:
            current = sec.group(1).strip()
            updated.append(line)
            continue
        if current == section and old_version is None:
            m = pattern.match(line.rstrip("\r\n"))
            if m:
                old_version = m.group(2)
                newline = "\r\n" if line.endswith("\r\n") else ("\n" if line.endswith("\n") else "")
                updated.append(f"{m.group(1)}{new_version}{m.group(3)}{newline}")
                continue
        updated.append(line)
    if old_version is None:
        raise ValueError(f"Could not find expected version entry in [{section}] of {path}")
    if not dry_run:
        path.write_text("".join(updated), encoding="utf-8")
    return old_version, new_version


def read_tui_readme_version(path: pathlib.Path) -> str:
    for line in path.read_text(encoding="utf-8").splitlines():
        m = TUI_README_RE.match(line)
        if m:
            return m.group(2)
    raise ValueError(f"Could not find qqmusic-tui version snippet in {path}")


def replace_tui_readme_version(path: pathlib.Path, new_version: str, dry_run: bool) -> tuple[str, str]:
    lines = path.read_text(encoding="utf-8").splitlines(keepends=True)
    old_version = None
    updated = []
    for line in lines:
        if old_version is None:
            m = TUI_README_RE.match(line.rstrip("\r\n"))
            if m:
                old_version = m.group(2)
                newline = "\r\n" if line.endswith("\r\n") else ("\n" if line.endswith("\n") else "")
                updated.append(f"{m.group(1)}{new_version}{m.group(3)}{newline}")
                continue
        updated.append(line)
    if old_version is None:
        raise ValueError(f"Could not find qqmusic-tui version snippet in {path}")
    if not dry_run:
        path.write_text("".join(updated), encoding="utf-8")
    return old_version, new_version


def latest_tag(root: pathlib.Path, pattern: str) -> str:
    result = subprocess.run(
        ["git", "tag", "-l", pattern, "--sort=-v:refname"],
        cwd=root,
        check=True,
        capture_output=True,
        text=True,
    )
    tags = [t.strip() for t in result.stdout.splitlines() if t.strip()]
    return tags[0] if tags else "(none)"


def tag_exists(root: pathlib.Path, tag: str) -> bool:
    result = subprocess.run(
        ["git", "rev-parse", "-q", "--verify", f"refs/tags/{tag}"],
        cwd=root,
        capture_output=True,
        text=True,
    )
    return result.returncode == 0


def validate_semver(version: str) -> None:
    if not SEMVER_RE.match(version):
        raise SystemExit(
            f"Error: '{version}' is not a valid SemVer string (pass e.g. 0.1.0 or 0.1.0-rc.1 without 'v' / 'sdk-v' / 'tui-v' prefix)."
        )


def cmd_check(root: pathlib.Path) -> int:
    root_toml = root / "Cargo.toml"
    api_toml = root / "crates/qqmusic-api/Cargo.toml"
    derive_toml = root / "crates/qqmusic-api-derive/Cargo.toml"
    tui_toml = root / "crates/qqmusic-tui/Cargo.toml"
    tui_readme = root / "crates/qqmusic-tui/README.md"

    api_ver = read_section_value(api_toml, "package", PKG_VER_RE)
    derive_ver = read_section_value(derive_toml, "package", PKG_VER_RE)
    ws_api_ver = read_section_value(
        root_toml, "workspace.dependencies", re.compile(WS_DEP_RE_TMPL.format(name="qqmusic-api"))
    )
    ws_derive_ver = read_section_value(
        root_toml, "workspace.dependencies", re.compile(WS_DEP_RE_TMPL.format(name="qqmusic-api-derive"))
    )
    tui_ver = read_section_value(tui_toml, "package", PKG_VER_RE)
    tui_readme_ver = read_tui_readme_version(tui_readme)

    print("SDK versions:")
    print(f"  crates/qqmusic-api/Cargo.toml            : {api_ver}")
    print(f"  crates/qqmusic-api-derive/Cargo.toml     : {derive_ver}")
    print(f"  Cargo.toml [workspace.dependencies] api  : {ws_api_ver}")
    print(f"  Cargo.toml [workspace.dependencies] drv  : {ws_derive_ver}")
    print(f"  Latest sdk-v* tag                        : {latest_tag(root, 'sdk-v*')}")
    print()
    print("TUI versions:")
    print(f"  crates/qqmusic-tui/Cargo.toml            : {tui_ver}")
    print(f"  crates/qqmusic-tui/README.md             : {tui_readme_ver}")
    print(f"  Latest tui-v* tag                        : {latest_tag(root, 'tui-v*')}")
    print()
    print(f"Legacy v* tag                              : {latest_tag(root, 'v*')}")

    errors = []
    if len({api_ver, derive_ver, ws_api_ver, ws_derive_ver}) != 1:
        errors.append("SDK versions are out of sync across Cargo.toml files.")
    if tui_ver != tui_readme_ver:
        errors.append("TUI version in crates/qqmusic-tui/Cargo.toml does not match crates/qqmusic-tui/README.md.")

    if errors:
        print()
        for err in errors:
            print(f"ERROR: {err}", file=sys.stderr)
        return 1

    print("\nStatus: OK (SDK and TUI version declarations are internally consistent)")
    return 0


def refresh_lockfile(root: pathlib.Path, dry_run: bool) -> None:
    if dry_run:
        print("  [dry-run] would run: cargo update --workspace --offline")
        return
    subprocess.run(
        ["cargo", "update", "--workspace", "--offline"],
        cwd=root,
        check=True,
    )


def cmd_bump_sdk(root: pathlib.Path, version: str, dry_run: bool) -> int:
    validate_semver(version)
    tag = f"sdk-v{version}"
    if tag_exists(root, tag):
        raise SystemExit(f"Error: git tag '{tag}' already exists.")

    root_toml = root / "Cargo.toml"
    api_toml = root / "crates/qqmusic-api/Cargo.toml"
    derive_toml = root / "crates/qqmusic-api-derive/Cargo.toml"

    changes = [
        ("crates/qqmusic-api/Cargo.toml", *replace_section_value(api_toml, "package", PKG_VER_RE, version, dry_run)),
        (
            "crates/qqmusic-api-derive/Cargo.toml",
            *replace_section_value(derive_toml, "package", PKG_VER_RE, version, dry_run),
        ),
        (
            "Cargo.toml (qqmusic-api)",
            *replace_section_value(
                root_toml,
                "workspace.dependencies",
                re.compile(WS_DEP_RE_TMPL.format(name="qqmusic-api")),
                version,
                dry_run,
            ),
        ),
        (
            "Cargo.toml (qqmusic-api-derive)",
            *replace_section_value(
                root_toml,
                "workspace.dependencies",
                re.compile(WS_DEP_RE_TMPL.format(name="qqmusic-api-derive")),
                version,
                dry_run,
            ),
        ),
    ]

    prefix = "[dry-run] " if dry_run else ""
    print(f"{prefix}Bumped SDK version to {version} (tag: {tag}):")
    for label, old, new in changes:
        print(f"  {label}: {old} -> {new}")
    refresh_lockfile(root, dry_run)
    print("\nNext steps:")
    print("  1. Inspect diff: git diff")
    print("  2. Run SDK verification gates from SKILL.md")
    print(f"  3. Commit: git commit -m 'chore(sdk): 发布 {tag}'")
    print(f"  4. Tag:    git tag -a {tag} -m 'Release {tag}'")
    print(f"  5. Push:   git push origin main && git push origin {tag}")
    return 0


def cmd_bump_tui(root: pathlib.Path, version: str, dry_run: bool) -> int:
    validate_semver(version)
    tag = f"tui-v{version}"
    if tag_exists(root, tag):
        raise SystemExit(f"Error: git tag '{tag}' already exists.")

    tui_toml = root / "crates/qqmusic-tui/Cargo.toml"
    tui_readme = root / "crates/qqmusic-tui/README.md"

    changes = [
        ("crates/qqmusic-tui/Cargo.toml", *replace_section_value(tui_toml, "package", PKG_VER_RE, version, dry_run)),
        ("crates/qqmusic-tui/README.md", *replace_tui_readme_version(tui_readme, version, dry_run)),
    ]

    prefix = "[dry-run] " if dry_run else ""
    print(f"{prefix}Bumped TUI version to {version} (tag: {tag}):")
    for label, old, new in changes:
        print(f"  {label}: {old} -> {new}")
    refresh_lockfile(root, dry_run)
    print("\nNext steps:")
    print("  1. Inspect diff: git diff")
    print("  2. Run TUI verification gates from SKILL.md")
    print(f"  3. Commit: git commit -m 'chore(tui): 发布 {tag}'")
    print(f"  4. Tag:    git tag -a {tag} -m 'Release {tag}'")
    print(f"  5. Push:   git push origin main && git push origin {tag}")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="Check or bump SDK / TUI versions independently.")
    sub = parser.add_subparsers(dest="command", required=True)

    sub.add_parser("check", help="Validate version consistency and show latest tags.")

    for target in ("sdk", "tui"):
        p = sub.add_parser(target, help=f"Bump {target.upper()} version independently.")
        p.add_argument("version", help="SemVer version without prefix (e.g. 0.1.0 or 0.1.0-rc.1).")
        p.add_argument("--dry-run", action="store_true", help="Preview changes without modifying files.")

    args = parser.parse_args()
    root = repo_root()
    if args.command == "check":
        return cmd_check(root)
    if args.command == "sdk":
        return cmd_bump_sdk(root, args.version, args.dry_run)
    if args.command == "tui":
        return cmd_bump_tui(root, args.version, args.dry_run)
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
