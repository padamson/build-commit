# Changelog

All notable changes to this project are documented here.
The format is based on [Keep a Changelog](https://keepachangelog.com/).

## [Unreleased]

## [0.1.0] - 2026-12-13

### Added

- `build-commit` crate: `build_commit::emit` for setting a build-time version string that is bare for a packaged copy or clean `v<version>` release tag and names the git commit (`(<sha>)`, `(<sha>-dirty)`, or `(commit unknown)`) for every other build.
- `build-commit` agent skill (`skills/build-commit/`): guidance for wiring `build_commit::emit`, choosing `sources`, and verifying release binaries.

[Unreleased]: https://github.com/padamson/build-commit/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/padamson/build-commit/releases/tag/v0.1.0
