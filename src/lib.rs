//! Name the git commit in a CLI's `--version` for every build but the
//! release.
//!
//! Called from a build script, [`emit`] sets an environment variable to
//! the crate's version, bare for the release and followed by the commit
//! for any other build, for the binary to print as its version:
//!
//! | Built from | Value |
//! |---|---|
//! | Packaged copy (`.cargo_vcs_info.json` present) | `0.1.0` |
//! | Clean checkout at `v0.1.0`, or `cargo install --git <url> --tag v0.1.0` | `0.1.0` |
//! | Clean checkout at any other commit | `0.1.0 (abc1234)` |
//! | Checkout whose sources differ from `HEAD` | `0.1.0 (abc1234-dirty)` |
//! | No `.git` at `repo_root`, or git cannot read it | `0.1.0 (commit unknown)` |

mod build_id;
mod git_location;
mod refs;

use std::ffi::OsStr;
use std::path::Path;
use std::process::Command;

use build_id::Source;

/// What [`emit`] needs from the calling build script.
pub struct Options<'a> {
    /// The files and directories the binary is built from besides the
    /// standard ones, relative to the crate's directory: an `assets`
    /// directory read by `include_str!`, or another workspace crate's `src`.
    /// `&[]` when there are none. Each is a path, not a pattern, and one that
    /// does not exist when the build script runs is not watched, and a
    /// warning names it unless it is one that [`emit`] adds.
    ///
    /// [`emit`] adds `Cargo.toml`, `Cargo.lock`, `build.rs`, `src`, and
    /// `.gitignore` in the crate's directory, and `Cargo.toml`, `Cargo.lock`,
    /// and `.gitignore` at [`Options::repo_root`].
    pub sources: &'a [&'a str],
    /// The repository root, relative to the crate's directory (`"."` for a
    /// crate at the repository root, `"../.."` for one under `crates/<name>/`).
    pub repo_root: &'a str,
    /// The environment variable the build id is set in, read by the
    /// binary with `env!`.
    pub env_name: &'a str,
}

/// Set `options.env_name` to the build id, and tell cargo when to run the
/// build script again.
///
/// In the build script's `main`:
///
/// ```no_run
/// build_commit::emit(&build_commit::Options {
///     sources: &[],
///     repo_root: ".",
///     env_name: "CRATE_VERSION_WITH_BUILD",
/// });
/// ```
///
/// # Panics
///
/// Panics if `CARGO_PKG_VERSION` is not set in the environment, or if
/// [`Options::repo_root`] is empty.
pub fn emit(options: &Options) {
    // The calling crate's version, which cargo sets for its build script.
    // `env!` here would be build-commit's own.
    let version = std::env::var("CARGO_PKG_VERSION")
        .expect("cargo sets CARGO_PKG_VERSION for a build script");

    let repo_root = refs::repo_root(options.repo_root).expect(
        "build_commit::Options::repo_root is empty; pass \".\" for a crate at the repository root",
    );

    // A packaged copy (crates.io, an unpacked `.crate`) carries cargo's
    // `.cargo_vcs_info.json`. Check it before `.git` so a packaged copy
    // unpacked inside another repository still prints the bare version.
    if exists(".cargo_vcs_info.json") {
        rerun_if_changed([".cargo_vcs_info.json"]);
        set(options.env_name, &version, &Source::Packaged);
        return;
    }

    for path in refs::missing_sources(repo_root, options.sources, exists) {
        warn(&format!(
            "sources lists \"{path}\", which does not exist relative to the crate's directory; --version cannot see edits to it"
        ));
    }
    let sources = refs::all_sources(repo_root, options.sources);

    // Only the crate's own checkout (`.git` is a file in a worktree): git
    // run from anywhere else walks up to whatever repository is around it,
    // a project that vendors the crate or a home directory under git, and
    // names that one's HEAD. It walks up past a `.git` that is not a
    // repository too, which `--show-cdup` at `repo_root` shows by naming the
    // way up.
    if !exists(&refs::under_root(repo_root, ".git"))
        || git(["-C", repo_root, "rev-parse", "--show-cdup"]).is_ok_and(|up| !up.is_empty())
    {
        // Only the sources: with no watch, cargo re-runs the script on a
        // change to any file in the package. The first edit to one after a
        // `git init` looks again.
        watch_sources(&sources);
        set(options.env_name, &version, &Source::Unknown);
        return;
    }

    // Ahead of everything that can fail: a build that could not read git
    // has to run again once it can, to name its commit.
    watch_refs(&version, repo_root);
    watch_sources(&sources);

    let sha = match git(["rev-parse", "--short", "HEAD"]) {
        Ok(sha) => sha,
        Err(reason) => {
            warn(&format!(
                "git could not read HEAD in this checkout ({reason}); --version says the commit is unknown"
            ));
            set(options.env_name, &version, &Source::Unknown);
            return;
        }
    };

    warn_of_an_inner_repository(repo_root);
    let status = git(build_id::status_query(&sources));
    if let Err(reason) = &status {
        warn(&format!(
            "git could not compare the sources with HEAD ({reason}); --version marks the build -dirty"
        ));
    }
    let dirty = build_id::is_dirty(status.as_deref().ok());

    // `for-each-ref`, not `git tag`: with `column.ui=always`, `git tag`
    // prints several tags to a line even into a pipe.
    //
    // A failed query is not "no tags": on the release commit it would print
    // a sha. Keep the sha, which cannot pass for a release, and say so.
    let tags = git([
        "for-each-ref",
        "--points-at",
        "HEAD",
        "--format=%(refname)",
        "refs/tags",
    ])
    .unwrap_or_else(|reason| {
        warn(&format!(
            "git could not list the tags at HEAD ({reason}); --version names the commit"
        ));
        String::new()
    });
    let origin = local_origin_refs(repo_root);
    let origin_refs = origin
        .as_ref()
        .map(|(head, listing)| build_id::refs_at(listing, head))
        .unwrap_or_default();
    let refs: Vec<&str> = tags.lines().chain(origin_refs).collect();

    set(
        options.env_name,
        &version,
        &Source::Commit {
            sha: &sha,
            dirty,
            refs: &refs,
        },
    );
}

fn set(env_name: &str, version: &str, source: &Source) {
    println!(
        "cargo:rustc-env={env_name}={}",
        build_id::build_id(version, source)
    );
}

fn warn(message: &str) {
    println!("cargo:warning={}", one_line(message));
}

/// Re-run when the answer can have changed: a checkout, a commit, the
/// release tag, a repack, the index. Which paths stand for those is
/// `refs::ref_watches`'s decision, or `refs::unread_watches`'s when git
/// does not answer.
fn watch_refs(version: &str, repo_root: &str) {
    // `Err` on a detached HEAD, where a commit rewrites HEAD itself.
    let branch = git(["symbolic-ref", "-q", "HEAD"]).ok();
    let resolved = git(refs::ref_query(version, branch.as_deref())).unwrap_or_default();
    let resolved: Vec<&str> = resolved.lines().collect();
    match refs::ref_watches(&resolved, exists) {
        Some(paths) => rerun_if_changed(paths),
        // git cannot run here (not on PATH, or it refuses the checkout), so
        // the build says the commit is unknown. Watching PATH and the paths
        // named without git tries again when git may have appeared and at
        // the next checkout or commit, without re-running on every build.
        None => {
            rerun_if_changed(refs::unread_watches(repo_root, exists));
            println!("cargo:rerun-if-env-changed=PATH");
        }
    }
}

/// Name the `repo_root` to set when git, run in the crate's directory, reads
/// a repository inside the one at `repo_root` (a submodule). The sources at
/// `repo_root` are outside it, so the status query fails on every build.
fn warn_of_an_inner_repository(repo_root: &str) {
    let Ok(up) = git(["rev-parse", "--show-cdup"]) else {
        return;
    };
    let top_level = refs::top_level(&up);
    let resolved = |path: &str| Path::new(path).canonicalize().ok();
    if resolved(top_level) != resolved(repo_root) {
        warn(&format!(
            "the crate is in a git repository of its own, not the one at repo_root (\"{repo_root}\"); set repo_root to \"{top_level}\""
        ));
    }
}

fn watch_sources(sources: &[String]) {
    rerun_if_changed(refs::source_watches(sources, exists));
}

/// The full `HEAD` commit and `git ls-remote` output of `origin`, in cargo's
/// checkout of a git dependency (marked by `.cargo-ok`). cargo clones it from
/// its own copy on this machine, which holds the tag it was asked for; the
/// checkout does not. `None` anywhere else, where `origin` may be a network
/// call away.
fn local_origin_refs(repo_root: &str) -> Option<(String, String)> {
    if !exists(&refs::under_root(repo_root, ".cargo-ok")) {
        return None;
    }
    let head = git(["rev-parse", "HEAD"]).ok()?;
    let url = git(["remote", "get-url", "origin"]).ok()?;
    let listing = git(build_id::origin_refs_query(&url)).ok()?;
    Some((head, listing))
}

/// Whether `path`, relative to the crate's directory, exists.
fn exists(path: &str) -> bool {
    Path::new(path).exists()
}

fn rerun_if_changed(paths: impl IntoIterator<Item = impl std::fmt::Display>) {
    for path in paths {
        println!("cargo:rerun-if-changed={path}");
    }
}

/// Trimmed stdout of a git command that succeeded, empty when it printed
/// nothing; why it failed otherwise.
fn git(args: impl IntoIterator<Item = impl AsRef<OsStr>>) -> Result<String, String> {
    let mut git = Command::new("git");
    git_location::clear_git_location(&mut git);
    // The status query reads its sources with `--literal-pathspecs`, which
    // git refuses beside any other global pathspec setting.
    for var in [
        "GIT_GLOB_PATHSPECS",
        "GIT_ICASE_PATHSPECS",
        "GIT_LITERAL_PATHSPECS",
        "GIT_NOGLOB_PATHSPECS",
    ] {
        git.env_remove(var);
    }
    let out = git
        .args(args)
        .output()
        .map_err(|e| format!("could not run git: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(match stderr.trim() {
            "" => format!("git {}", out.status),
            stderr => stderr.to_string(),
        });
    }
    let stdout =
        String::from_utf8(out.stdout).map_err(|_| "git printed bytes that are not UTF-8")?;
    Ok(stdout.trim().to_string())
}

/// `text` on one line. cargo reads each line a build script prints as its
/// own instruction, so a second line of git's stderr in a warning would be
/// dropped, or read as an instruction if it began with `cargo:`.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reason_over_several_lines_is_put_on_one() {
        let stderr = "fatal: detected dubious ownership in repository at '/r'\r\n\
                      To add an exception for this directory, call:\n\
                      \n\
                      \tgit config --global --add safe.directory /r\n";

        assert_eq!(
            one_line(stderr),
            "fatal: detected dubious ownership in repository at '/r' \
             To add an exception for this directory, call: \
             git config --global --add safe.directory /r"
        );
    }
}
