# build-commit

Name the git commit in a CLI's `--version` for every build but the
release.

## What it does

A binary built from `main` and a binary from the last release both print
the crate version, because `Cargo.toml`'s version doesn't move between
releases. So "rebuild from `main` to pick up the fix" is advice nobody can
check, and a months-old binary looks the same as one built this morning.

`build-commit` is a build-dependency that a CLI calls from its `build.rs`.
It sets an environment variable that the CLI passes to clap (or prints
directly) as its version string. The bare crate version means the release,
and every other build names its commit:

| Built from | `--version` prints |
|---|---|
| A packaged copy (crates.io, an unpacked `.crate`) | `0.1.0` |
| A clean checkout at the commit tagged `v0.1.0`, or `cargo install --git <url> --tag v0.1.0` | `0.1.0` |
| A clean checkout at any other commit | `0.1.0 (abc1234)` |
| A checkout whose sources differ from `HEAD`, untracked files included | `0.1.0 (abc1234-dirty)` |
| A tree with no `.git` (a ZIP download, a vendored git dependency), or a checkout git cannot read | `0.1.0 (commit unknown)` |

The build script runs git only in the crate's own checkout (with the
location variables a git hook exports cleared), and it re-runs when a
commit, a tag, a branch switch, the index, or an edit to one of the
crate's sources could change the answer.

This is the `build.rs` recipe that four of my repositories copied by hand
and fixed over six rounds of review, moved into one crate so that a fix is
a version bump instead of a port.

## Usage

1. Add `build-commit` as a build-dependency in `Cargo.toml`:

   ```toml
   [build-dependencies]
   build-commit = "0.1.1"
   ```

2. Call `build_commit::emit` from `build.rs`:

   ```rust
   fn main() {
       build_commit::emit(&build_commit::Options {
           sources: &[],
           repo_root: ".",
           env_name: "CRATE_VERSION_WITH_BUILD",
       });
   }
   ```

3. Hand that environment variable to clap:

   ```rust
   #[command(version = env!("CRATE_VERSION_WITH_BUILD"))]
   ```

   If the package builds more than one binary, set `version = env!(...)`
   on every binary's CLI; otherwise the extra binaries print clap's bare
   `CARGO_PKG_VERSION`.

### Workspace members

Set `repo_root` to the root of the git repository, relative to the member
crate's directory (`".."` for `<member>/`, `"../.."` for
`crates/<member>/`). For a member that is a git submodule, that is the
submodule's root, not the workspace's (with the workspace's, every build
is `-dirty`, and a warning names the `repo_root` to set).
Paths in `sources` stay relative to the member crate's directory. List any
sibling crates the binary compiles (for example, `"../core/src"` and
`"../core/Cargo.toml"`).

### Choosing `sources`

`emit` already counts these as sources:

- in the crate's directory: `Cargo.toml`, `Cargo.lock`, `build.rs`, `src`,
  and `.gitignore`
- at `repo_root`: `Cargo.toml`, `Cargo.lock`, and `.gitignore`

List anything else that affects the built binary, such as an `assets`
directory embedded with `include_str!` or `include_bytes!`, or a
`Cargo.lock` that is in neither place because the workspace root is a
subdirectory of the repository. An edit to a source is what turns a build
at the release tag into `-dirty`, and nothing reports one you left out.

Each entry in `sources` is passed to git as a literal path, not a glob.
An empty `repo_root` panics during the build script. A source path that
does not exist when `build.rs` runs is not watched (cargo re-runs a build
script on every build for a missing `rerun-if-changed` path), and a build
warning names it unless it is one of the standard inputs above.

### Verifying a release

In your release workflow, run the built binary with `--version` on each
target that can execute it and assert that it prints the bare
`CARGO_PKG_VERSION` with no commit suffix. That checks the whole wiring
end to end on the tagged commit.

## Limits

- **Packaged copies are always bare.** Any tree carrying cargo's
  `.cargo_vcs_info.json` prints the bare version, even if `cargo package`
  ran on an untagged commit.
- **`cargo install --git` branch installs depend on cargo's cache.**
  `--tag v<version>` reads the tag from cargo's local `origin` mirror and
  prints bare; a branch install at the tagged commit prints bare only if
  cargo's cache already holds that tag. Promise bare only for `--tag`.
- **No branch named `tags/v<version>`.** Cargo stores fetched tags under
  `refs/remotes/<remote>/tags/v<version>`, which collides with a branch of
  that name.
- **Changes outside watched paths.** `chmod` without `git add` and ignore
  rules in `core.excludesFile` do not change any watched path, so `-dirty`
  can lag until the next source edit or commit.
- **Recovery from `(commit unknown)`.** A tree built before `git init`, or
  a checkout git refused until `safe.directory` is added, stays
  `(commit unknown)` until the next source edit or commit (or a `PATH`
  change when git was missing).
- **`Cargo.lock` has to be committed or ignored.** cargo writes one before
  the build script runs, so in a repository that does neither, every build
  is `-dirty`.
- **The repository root's manifest always counts.** For a crate in a
  subdirectory with a workspace of its own, an edit to the root's
  `Cargo.toml` or `Cargo.lock` marks the build `-dirty` even though cargo
  does not read either.
- **Rebuild cost.** Watching the sources and the git index means a source
  edit or `git add` re-runs `build.rs`, and cargo then recompiles the
  package's targets even if the version string did not change.

## Agent skill

[![skills.sh](https://skills.sh/b/padamson/build-commit)](https://skills.sh/b/padamson/build-commit)

```bash
npx skills add padamson/build-commit
```

Works with [Claude Code](https://claude.ai/code),
[Codex](https://openai.com/codex/), [Cursor](https://cursor.com), and any
other [compatible agent](https://agentskills.io/clients). The install copies
the skill into your repo and records its source in `skills-lock.json`.

## Development

See [AGENTS.md](AGENTS.md) for development commands.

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
