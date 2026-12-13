---
name: build-commit
description: Use when a Rust CLI's --version should name the git commit it was built from, when a build.rs calls build_commit, or when replacing a hand-copied build.rs, build/build_id.rs, and build/git_location.rs recipe with the build-commit build-dependency; covers the source list, the release check, and why a bare version means the release.
license: MIT OR Apache-2.0
metadata:
  version: "0.2.0"
---

# build-commit

`build-commit` is a Rust build-dependency called from `build.rs`. It sets a
compile-time environment variable that a CLI prints for `--version`: the
bare crate version for a packaged copy or a clean checkout at `v<version>`,
and `(<sha>)`, `(<sha>-dirty)`, or `(commit unknown)` for every other
build.

## When to use

- Adding build-commit reporting to a Rust CLI's `--version`.
- Replacing a hand-copied `build.rs` / `build/build_id.rs` /
  `build/git_location.rs` recipe with `build-commit`.
- Auditing `Options::sources`, `Options::repo_root`, or a release
  workflow's `--version` check in a crate that uses `build-commit`.

Do not add `build-commit` to a library-only crate consumed as a git
dependency: `Cargo.lock` already records its exact commit.

## How it works

The contract is one invariant: **a bare version means the release, and
every other build identifies its source.**

1. Add `build-commit = "0.1"` under `[build-dependencies]` in `Cargo.toml`.
2. Call `build_commit::emit(&build_commit::Options { ... })` from
   `build.rs`.
3. Pass `env!("<ENV_NAME>")` to clap's `#[command(version = ...)]` on
   every binary target in the package.
4. In the release workflow, run the built binary with `--version` on every
   target that can execute it and assert the bare crate version.

### Common first-use mistakes

- **Omitting build inputs from `sources`.** `sources` drives both
  `git status` (for `-dirty`) and `cargo:rerun-if-changed`. Always include
  `Cargo.toml`, `Cargo.lock`, `build.rs`, `src`, `.gitignore`, and any
  directory or file embedded with `include_str!` or `include_bytes!`
  (for example, `assets`).
- **Passing globs or an empty slice in `sources`.** Each entry is a literal
  path relative to the crate's directory (`--literal-pathspecs`). An empty
  `sources` slice or an empty `repo_root` panics during the build script.
- **Wrong `repo_root` in a workspace member.** A member crate's `build.rs`
  runs in the member directory, so `repo_root` must point to the workspace
  root (`".."` or `"../.."`), while `sources` stays relative to the member
  directory (use relative paths like `"../../Cargo.lock"` for workspace
  files).
- **Forgetting a second binary.** Every binary in the package needs
  `version = env!("<ENV_NAME>")`, or clap falls back to the bare
  `CARGO_PKG_VERSION`.
- **Asserting the sha is always present (or always absent) in tests.**
  Tests that run in both dev checkouts and tagged-release CI jobs must
  match the output contract, not hardcode one environment.

## Reference

- [`references/usage.md`](references/usage.md): `Options` and `emit`
  signatures, output table, workspace example, and documented limits.
