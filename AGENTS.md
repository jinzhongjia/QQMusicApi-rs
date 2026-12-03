# AGENTS.md

Repository guidance for AI coding agents (Codex, Claude Code, Manus, etc.).

## Workspace Layout

- `crates/qqmusic-api`: Async Rust SDK for the QQ Music API (`unsafe_code = "forbid"`, pure-Rust default features with `tls-graviola`).
- `crates/qqmusic-api-derive`: Proc-macro crate tightly coupled with `qqmusic-api` (shares SDK version).
- `crates/qqmusic-tui`: Terminal player (`qqm`) and IPC/player crate with its own independent version.

## Repository Skills

Project-scoped skills live in `.agents/skills/` (with symlinks in `.claude/skills/`). Read and follow the matching `SKILL.md` before acting:

- **Release management** (`.agents/skills/release/SKILL.md`): Mandatory whenever bumping versions, creating tags, or publishing Releases. This repository releases **SDK** (`sdk-vX.Y.Z`) and **TUI** (`tui-vX.Y.Z`) independently via `.github/workflows/release.yml`.

## Local Quality Gates

Run before committing or pushing code changes:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
```

## Git Conventions

- Split unrelated changes into clean, logical commits.
- Never include LLM co-author trailers in commit messages.
- Do not create legacy `v*` release tags; use `sdk-v*` for SDK releases and `tui-v*` for TUI releases.
