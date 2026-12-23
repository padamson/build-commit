# Changelog

All notable changes to this project are documented here.
The format is based on [Keep a Changelog](https://keepachangelog.com/).

## [Unreleased]

## [0.1.1] - 2026-12-23

### Added

- A build warning names each path in `Options::sources` that does not exist, such as a typo. (Not the standard inputs below, which a crate can lack.)

### Changed

- `emit` adds the standard build inputs to `Options::sources` itself: `Cargo.toml`, `Cargo.lock`, `build.rs`, `src`, and `.gitignore` in the crate's directory, and `Cargo.toml`, `Cargo.lock`, and `.gitignore` at `repo_root`. Require `"0.1.1"`, then list only a crate's other inputs, or pass `&[]` (which used to panic). An existing list that names the standard ones still works, but one that left some out can now print `-dirty` where it did not before (a `Cargo.lock` that is neither committed nor ignored does so on every build).
- A crate in a git repository of its own, such as a submodule, whose `repo_root` names the repository around it now prints `-dirty` on every build, and a warning names the `repo_root` to set.

## [0.1.0] - 2026-12-13

### Added

- `build-commit` crate: `build_commit::emit` for setting a build-time version string that is bare for a packaged copy or clean `v<version>` release tag and names the git commit (`(<sha>)`, `(<sha>-dirty)`, or `(commit unknown)`) for every other build.
- `build-commit` agent skill (`skills/build-commit/`): guidance for wiring `build_commit::emit`, choosing `sources`, and verifying release binaries.

[Unreleased]: https://github.com/padamson/build-commit/compare/v0.1.1...HEAD
[0.1.1]: https://github.com/padamson/build-commit/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/padamson/build-commit/releases/tag/v0.1.0
