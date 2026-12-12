# build-commit

Name the git commit in a CLI's `--version` for every build but the
release.

**Status:** in development. Nothing is released yet, and the interface
below is the plan rather than a description of working code.

## What it does

A binary built from `main` and a binary from the last release both print
the crate version, because `Cargo.toml`'s version doesn't move between
releases. So "rebuild from `main` to pick up the fix" is advice nobody can
check, and a months-old binary looks the same as one built this morning.

`build-commit` is a build-dependency that a CLI calls from its `build.rs`.
It sets an environment variable the CLI hands to clap as its version
string. The bare crate version means the release, and every other build
names its commit:

| Built from | `--version` prints |
|---|---|
| A packaged copy (crates.io, an unpacked `.crate`) | `0.1.0` |
| A clean checkout at the commit tagged `v0.1.0`, or `cargo install --git <url> --tag v0.1.0` | `0.1.0` |
| A clean checkout at any other commit | `0.1.0 (abc1234)` |
| A checkout whose sources differ from `HEAD`, untracked files included | `0.1.0 (abc1234-dirty)` |
| A tree with no `.git` (a ZIP download, a vendored git dependency), or a checkout git cannot read | `0.1.0 (commit unknown)` |

The build script runs git only in the crate's own checkout (with the
location variables a git hook exports cleared), and it re-runs when a
commit, a tag, a branch switch, or an edit to one of the crate's sources
could change the answer.

This is the `build.rs` recipe that four of my repositories copied by hand
and fixed over six rounds of review, moved into one crate so that a fix is
a version bump instead of a port.

## Planned usage

In `Cargo.toml`:

```toml
[build-dependencies]
build-commit = "0.1"
```

In `build.rs`, list every input to the build, since an edit to one of
them is what makes a build at the release tag print `-dirty`:

```rust
fn main() {
    build_commit::emit(&build_commit::Options {
        sources: &["Cargo.toml", "Cargo.lock", "build.rs", "src", ".gitignore"],
        repo_root: ".",
        env_name: "CRATE_VERSION_WITH_BUILD",
    });
}
```

With clap derive:

```rust
#[command(version = env!("CRATE_VERSION_WITH_BUILD"))]
```

A workspace member sets `repo_root` to the workspace root (`../..` for a
crate under `crates/<name>/`).

## Agent skill

[![skills.sh](https://skills.sh/b/padamson/build-commit)](https://skills.sh/padamson/build-commit)

```bash
npx skills add padamson/build-commit
```

Works with [Claude Code](https://claude.ai/code),
[Codex](https://openai.com/codex/), [Cursor](https://cursor.com), and any
other [compatible agent](https://agentskills.io/clients). The install copies
the skill into your repo and records its source in `skills-lock.json`.

The skill is hidden from installers until the first release.

## Development

See [CLAUDE.md](CLAUDE.md) for development commands.

### Prerequisites

- [Rust toolchain](https://rustup.rs/) (MSRV: 1.88)
- [prek](https://github.com/j178/prek) for pre-commit hooks: `cargo install prek && prek install --overwrite`

### Build and test

```bash
cargo build
cargo nextest run
```

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or
  <http://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or
  <http://opensource.org/licenses/MIT>)

at your option.
