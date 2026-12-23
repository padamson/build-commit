# build-commit usage

## Public API

```rust
pub struct Options<'a> {
    pub sources: &'a [&'a str],
    pub repo_root: &'a str,
    pub env_name: &'a str,
}

pub fn emit(options: &Options);
```

- `sources`: literal paths (files or directories) relative to the crate's
  directory, besides the ones `emit` adds: `Cargo.toml`, `Cargo.lock`,
  `build.rs`, `src`, and `.gitignore` there, and `Cargo.toml`,
  `Cargo.lock`, and `.gitignore` at `repo_root`. Pass `&[]` when there are
  no others. (Requires 0.1.1; 0.1.0 adds none of these.)
  Paths that do not exist when `build.rs` runs are skipped from
  `cargo:rerun-if-changed` so cargo does not re-run the script on every
  build, and a `cargo:warning` names each one that `emit` does not add itself.
- `repo_root`: repository root relative to the crate's directory (`"."` at
  the repo root, `"../.."` under `crates/<name>/`). Panics if empty.
- `env_name`: environment variable exported via `cargo:rustc-env` and read
  by the binary with `env!`.

`emit` reads `CARGO_PKG_VERSION` from the environment (set by cargo for
build scripts) and panics if it is missing.

## Output table

| Built from | Value of `env_name` |
|---|---|
| Packaged copy (`.cargo_vcs_info.json` present) | `0.1.0` |
| Clean checkout at `v0.1.0`, or `cargo install --git <url> --tag v0.1.0` | `0.1.0` |
| Clean checkout at any other commit | `0.1.0 (abc1234)` |
| Checkout whose sources differ from `HEAD` (untracked files included) | `0.1.0 (abc1234-dirty)` |
| No `.git` at `repo_root`, non-repository `.git`, or git cannot read `HEAD` | `0.1.0 (commit unknown)` |

## Single-crate example

```rust
// build.rs
fn main() {
    build_commit::emit(&build_commit::Options {
        sources: &[],
        repo_root: ".",
        env_name: "CRATE_VERSION_WITH_BUILD",
    });
}
```

## Workspace-member example

For a binary crate at `crates/my-cli/`:

```rust
// crates/my-cli/build.rs
fn main() {
    build_commit::emit(&build_commit::Options {
        // A sibling crate the binary compiles.
        sources: &["../core/Cargo.toml", "../core/src"],
        repo_root: "../..",
        env_name: "MY_CLI_VERSION",
    });
}
```

`emit` adds the workspace root's `Cargo.toml`, `Cargo.lock`, and
`.gitignore`. It does not find sibling crates, so list each one whose edits
should mark the binary `-dirty`.

## Replacing a hand-copied recipe

When migrating from a repo that copied `build.rs`, `build/build_id.rs`, and
`build/git_location.rs`:

1. Add `build-commit = "0.1.1"` to `[build-dependencies]` and delete
   `build/build_id.rs` and `build/git_location.rs`.
2. Replace `build.rs` with the `build_commit::emit` call, keeping the
   repo's `env_name` and the entries of its `SOURCES` list that `emit` does
   not add.
3. Keep the repo's release-workflow `--version` check and any test that
   verifies `include_str!`/`include_bytes!` paths fall under the sources.

## Documented limits

- A packaged copy (`.cargo_vcs_info.json` present) is always bare, even if
  `cargo package` ran on an untagged commit.
- `cargo install --git <url> --tag v<version>` prints bare by reading
  cargo's local `origin` mirror (guarded by `.cargo-ok` and restricted to
  the `file` protocol). A branch install at the tagged commit prints bare
  only if cargo's cache already holds the tag.
- Do not create a branch named `tags/v<version>`: cargo maps fetched tags
  to `refs/remotes/<remote>/tags/v<version>`.
- A `Cargo.lock` that is neither committed nor ignored makes every build
  `-dirty`.
- The `Cargo.toml` and `Cargo.lock` at `repo_root` count even for a crate
  in a subdirectory with a workspace of its own.
- `chmod` without `git add` and rules in `core.excludesFile` do not touch
  watched paths, so `-dirty` can lag until the next edit or commit.
- A tree built before `git init`, or a checkout git refused until
  `safe.directory` is added, stays `(commit unknown)` until the next
  source edit or commit (or a `PATH` change when git was missing).
- Git location variables (`GIT_DIR`, `GIT_WORK_TREE`, etc.) and global
  pathspec variables are cleared on every git invocation, so a git hook
  cannot redirect `build.rs` to another repository.
