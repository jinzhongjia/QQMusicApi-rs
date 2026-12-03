---
name: release
description: Independent release workflow for QQMusicApi-rs separating SDK library releases (sdk-v*) from TUI application releases (tui-v*). Use whenever bumping versions, cutting a release, creating release tags, publishing GitHub Releases for SDK (qqmusic-api + qqmusic-api-derive) or TUI (qqmusic-tui / qqm), or diagnosing release CI failures.
---

# Release Management (SDK vs TUI)

This repository publishes two independent release tracks through `.github/workflows/release.yml`. Never mix both tracks into one tag and never create new legacy `v*` tags.

| Track | Scope | Tag & GitHub Release Title | CI Artifacts | Files Updated on Bump |
| --- | --- | --- | --- | --- |
| **SDK** | `qqmusic-api` + `qqmusic-api-derive` (always same version) | `sdk-vX.Y.Z` (or `sdk-vX.Y.Z-rc.1`) | GitHub Release only (no crates.io publish; CI runs full SDK verification & doc checks) | `crates/qqmusic-api/Cargo.toml`, `crates/qqmusic-api-derive/Cargo.toml`, `Cargo.toml` (`[workspace.dependencies]`), `Cargo.lock` |
| **TUI** | `qqmusic-tui` (`qqm` binary & IPC crate) | `tui-vX.Y.Z` (or `tui-vX.Y.Z-rc.1`) | GitHub Release with 5-target `qqm` archives + `SHA256SUMS` | `crates/qqmusic-tui/Cargo.toml`, `crates/qqmusic-tui/README.md`, `Cargo.lock` |

## 1. Identify Target Track First

Before modifying any file, determine whether the user wants to release:

- **SDK only** (`sdk-v*`)
- **TUI only** (`tui-v*`)
- **Both SDK and TUI**: execute them as **two separate releases in order — SDK first, then TUI**, each with its own version-bump commit and its own tag (`sdk-v...`, then `tui-v...`) so the TUI release builds cleanly on the updated SDK version and Lockfile.

If the user's request is ambiguous (for example "发个新版" without specifying SDK or TUI), check commits since the latest tags (`git log <last-tag>..HEAD --stat`) and confirm the target track and version number before tagging.

## 2. Standard Release Workflow

### Step 1 — Pre-flight Check

Ensure `main` is clean and synced with `origin/main`, then inspect current versions and tags:

```bash
git status --short
python3 .agents/skills/release/scripts/bump_version.py check
```

Inspect commits relevant to the target track since its previous tag (fall back to the latest legacy `v*` tag if no track-specific tag exists yet):

```bash
# SDK changes
git log <prev-sdk-or-legacy-tag>..HEAD --oneline -- crates/qqmusic-api crates/qqmusic-api-derive
# TUI changes
git log <prev-tui-or-legacy-tag>..HEAD --oneline -- crates/qqmusic-tui
```

Choose the next SemVer `X.Y.Z` (or pre-release `X.Y.Z-rc.N`, which `.github/workflows/release.yml` automatically marks as a GitHub pre-release).

### Step 2 — Bump Version Deterministically

Always use the bundled script rather than hand-editing version fields:

```bash
# SDK release
python3 .agents/skills/release/scripts/bump_version.py sdk <X.Y.Z>

# TUI release
python3 .agents/skills/release/scripts/bump_version.py tui <X.Y.Z>
```

Verify the diff only touches the intended track's files plus `Cargo.lock`:

```bash
git diff --stat
python3 .agents/skills/release/scripts/bump_version.py check
```

### Step 3 — Run Track Verification Gates Locally

Run the exact gates enforced by CI before committing or tagging.

**For SDK (`sdk-v*`)**:

```bash
cargo fmt --all --check
cargo clippy -p qqmusic-api -p qqmusic-api-derive --all-targets --all-features --locked -- -D warnings
cargo clippy -p qqmusic-api -p qqmusic-api-derive --all-targets --no-default-features --locked -- -D warnings
cargo test -p qqmusic-api -p qqmusic-api-derive --locked
cargo test -p qqmusic-api --doc --locked
RUSTDOCFLAGS="-D warnings" cargo doc -p qqmusic-api -p qqmusic-api-derive --no-deps --all-features --locked
RUSTDOCFLAGS="-D warnings" cargo doc -p qqmusic-api --no-deps --no-default-features --locked
```

**For TUI (`tui-v*`)**:

```bash
cargo fmt --all --check
cargo clippy -p qqmusic-tui --all-targets --all-features --locked -- -D warnings
cargo test -p qqmusic-tui --locked
cargo build -p qqmusic-tui --release --locked
```

### Step 4 — Commit, Tag, and Push

Commit the version bump using the repository's commit conventions (clean subject, no LLM co-author trailer, configured author email):

```bash
# SDK
git add Cargo.toml Cargo.lock crates/qqmusic-api/Cargo.toml crates/qqmusic-api-derive/Cargo.toml
git commit -m "chore(sdk): 发布 sdk-v<X.Y.Z>"
git tag -a "sdk-v<X.Y.Z>" -m "Release sdk-v<X.Y.Z>"
git push origin main && git push origin "sdk-v<X.Y.Z>"

# TUI
git add Cargo.lock crates/qqmusic-tui/Cargo.toml crates/qqmusic-tui/README.md
git commit -m "chore(tui): 发布 tui-v<X.Y.Z>"
git tag -a "tui-v<X.Y.Z>" -m "Release tui-v<X.Y.Z>"
git push origin main && git push origin "tui-v<X.Y.Z>"
```

### Step 5 — Monitor Release Workflow & Verify GitHub Release

Watch the triggered `Release` workflow until completion and confirm the GitHub Release exists with expected assets:

```bash
gh run list --workflow release.yml --limit 3
gh run watch <run-id> --exit-status
gh release view "<sdk-vX.Y.Z | tui-vX.Y.Z>"
```

- For **SDK**, confirm `sdk-verify` and `sdk-release` succeeded and release notes cover commits since the previous `sdk-v*` (or legacy `v*`) tag.
- For **TUI**, confirm all 5 build targets succeeded and the Release contains all 5 `qqm-tui-v<X.Y.Z>-<target>` archives plus `SHA256SUMS`.

## 3. Rules and Pitfalls

- **Never push `v*` tags**: `v0.0.1`–`v0.0.5` are legacy unified tags. `.github/workflows/release.yml` only triggers on `sdk-v*` and `tui-v*`.
- **Keep `qqmusic-api` and `qqmusic-api-derive` locked together**: CI fails `sdk-verify` if their versions diverge or disagree with the `sdk-v*` tag.
- **Never skip `Cargo.lock` refresh**: Release workflows build with `--locked`; stale `Cargo.lock` immediately fails CI.
- **SDK releases do not publish to crates.io**: Do not run `cargo publish` unless the user explicitly asks to change policy.
- **Dry-run before risky changes**: Trigger `.github/workflows/release.yml` via `gh workflow run release.yml -f target=<sdk|tui|both>` to test builds without publishing a Release.
