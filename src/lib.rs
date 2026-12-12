//! Name the git commit in a CLI's `--version` for every build but the
//! release.
//!
//! Called from a build script, [`emit`] sets an environment variable to
//! the crate's version, bare for the release and followed by the commit
//! for any other build, for the binary to print as its version.

mod build_id;
mod git_location;
mod refs;

use std::ffi::OsStr;
use std::path::Path;
use std::process::{Command, Stdio};

/// What [`emit`] needs from the calling build script.
pub struct Options<'a> {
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
///     env_name: "CRATE_VERSION_WITH_BUILD",
/// });
/// ```
pub fn emit(options: &Options) {
    // The calling crate's version, which cargo sets for its build script.
    // `env!` here would be build-commit's own.
    let version = std::env::var("CARGO_PKG_VERSION")
        .expect("cargo sets CARGO_PKG_VERSION for a build script");

    watch_refs(&version);

    let sha =
        git(["rev-parse", "--short", "HEAD"]).expect("git could not read HEAD in this checkout");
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
    .unwrap_or_else(|| {
        println!("cargo:warning=git could not list the tags at HEAD; --version names the commit");
        String::new()
    });
    let refs: Vec<&str> = tags.lines().collect();

    let id = build_id::build_id(
        &version,
        &build_id::Source::Commit {
            sha: &sha,
            refs: &refs,
        },
    );
    println!("cargo:rustc-env={}={id}", options.env_name);
}

/// Re-run on the paths `refs::ref_watches` names.
fn watch_refs(version: &str) {
    // `None` on a detached HEAD, where a commit rewrites HEAD itself.
    let branch = git(["symbolic-ref", "-q", "HEAD"]);
    let resolved = git(refs::ref_query(version, branch.as_deref())).unwrap_or_default();
    let resolved: Vec<&str> = resolved.lines().collect();
    if let Some(paths) = refs::ref_watches(&resolved, |path| Path::new(path).exists()) {
        for path in paths {
            println!("cargo:rerun-if-changed={path}");
        }
    }
}

/// Trimmed stdout of a git command that succeeded, empty when it printed
/// nothing; `None` when it failed.
fn git(args: impl IntoIterator<Item = impl AsRef<OsStr>>) -> Option<String> {
    let mut git = Command::new("git");
    git_location::clear_git_location(&mut git);
    let out = git
        .args(args)
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    Some(String::from_utf8(out.stdout).ok()?.trim().to_string())
}
