//! The version string `--version` prints, decided from what git reports.

/// Where the build's source came from, as far as git can tell.
pub(crate) enum Source<'a> {
    /// No commit to name: a source tree without git of its own (a ZIP
    /// download, a crate inside another repository), or a checkout git
    /// could not read.
    Unknown,
    /// HEAD, by its short `sha`; `dirty` when the sources differ from it,
    /// and the full names of the `refs` that point at it.
    Commit {
        sha: &'a str,
        dirty: bool,
        refs: &'a [&'a str],
    },
}

/// The version `--version` prints: bare for the release, followed by the
/// commit for anything else.
pub(crate) fn build_id(version: &str, source: &Source) -> String {
    match source {
        Source::Unknown => format!("{version} (commit unknown)"),
        Source::Commit {
            sha, dirty: true, ..
        } => format!("{version} ({sha}-dirty)"),
        Source::Commit { sha, refs, .. } => {
            if refs.iter().any(|name| is_release_tag(name, version)) {
                version.to_string()
            } else {
                format!("{version} ({sha})")
            }
        }
    }
}

/// The git arguments that list what differs from HEAD under `sources`,
/// untracked files included. `None` for no sources, where git would list
/// the whole repository.
pub(crate) fn status_query(sources: &[&str]) -> Option<Vec<String>> {
    if sources.is_empty() {
        return None;
    }
    // `--no-optional-locks`: a build must not take the index lock from a
    // git command the user is running.
    let query = [
        "--literal-pathspecs",
        "--no-optional-locks",
        "status",
        "--porcelain",
        "--untracked-files=normal",
        "--",
    ];
    Some(
        query
            .iter()
            .chain(sources)
            .map(|arg| arg.to_string())
            .collect(),
    )
}

/// Whether `git status --porcelain` over the sources, `status`, says they
/// differ from HEAD.
pub(crate) fn is_dirty(status: Option<&str>) -> bool {
    status.is_none_or(|changes| !changes.is_empty())
}

/// `refs/tags/v<version>`, or that tag under a remote's namespace, where
/// cargo keeps the tag a git dependency was asked for
/// (`refs/remotes/origin/tags/v<version>`). cargo gives a branch named
/// `tags/v<version>` the same name, so the repository must have none.
fn is_release_tag(name: &str, version: &str) -> bool {
    let tag = release_tag(version);
    name == tag
        || name
            .strip_prefix("refs/remotes/")
            .and_then(|name| name.split_once('/'))
            .is_some_and(|(_, name)| tag.strip_prefix("refs/") == Some(name))
}

/// The full name of the release tag, `refs/tags/v<version>`.
pub(crate) fn release_tag(version: &str) -> String {
    format!("refs/tags/v{version}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a clean tree at a commit with `refs` pointing at it prints.
    fn at(refs: &[&str]) -> String {
        build_id(
            "0.1.0",
            &Source::Commit {
                sha: "abc1234",
                dirty: false,
                refs,
            },
        )
    }

    #[test]
    fn a_tree_with_no_readable_commit_says_the_commit_is_unknown() {
        assert_eq!(
            build_id("0.1.0", &Source::Unknown),
            "0.1.0 (commit unknown)"
        );
    }

    #[test]
    fn a_commit_off_any_tag_prints_its_sha() {
        assert_eq!(at(&[]), "0.1.0 (abc1234)");
    }

    #[test]
    fn the_release_tag_prints_the_bare_version() {
        assert_eq!(at(&["refs/tags/v0.1.0"]), "0.1.0");
    }

    // `git describe --exact-match` reports one tag and prefers an annotated
    // one, so a lightweight release tag beside it was missed.
    #[test]
    fn the_release_tag_among_others_prints_the_bare_version() {
        assert_eq!(at(&["refs/tags/latest", "refs/tags/v0.1.0"]), "0.1.0");
    }

    // `cargo install --git <url> --tag v0.1.0` builds a checkout with no
    // tags; cargo's own copy of the repository holds the tag, under this
    // name.
    #[test]
    fn the_release_tag_in_cargos_copy_prints_the_bare_version() {
        assert_eq!(at(&["refs/remotes/origin/tags/v0.1.0"]), "0.1.0");
    }

    #[test]
    fn a_tag_for_another_version_still_prints_the_sha() {
        assert_eq!(at(&["refs/tags/v0.0.9"]), "0.1.0 (abc1234)");
    }

    // The release tag matches whole, so a `starts_with` check fails here.
    #[test]
    fn a_pre_release_tag_still_prints_the_sha() {
        assert_eq!(at(&["refs/tags/v0.1.0-rc.1"]), "0.1.0 (abc1234)");
    }

    #[test]
    fn a_branch_named_like_the_release_still_prints_the_sha() {
        assert_eq!(
            at(&[
                "refs/heads/v0.1.0",
                "refs/remotes/origin/v0.1.0",
                "refs/heads/tags/v0.1.0",
                "refs/remotes/origin/release/tags/v0.1.0",
            ]),
            "0.1.0 (abc1234)"
        );
    }

    #[test]
    fn edits_to_the_release_commit_print_the_sha_marked_dirty() {
        assert_eq!(
            build_id(
                "0.1.0",
                &Source::Commit {
                    sha: "abc1234",
                    dirty: true,
                    refs: &["refs/tags/v0.1.0"],
                }
            ),
            "0.1.0 (abc1234-dirty)"
        );
    }

    #[test]
    fn a_status_that_lists_a_change_is_dirty() {
        assert!(is_dirty(Some("?? src/new.rs")));
    }

    #[test]
    fn an_empty_status_is_clean() {
        assert!(!is_dirty(Some("")));
    }

    // Not knowing is not clean: a clean mark could pass for the release.
    #[test]
    fn a_status_git_could_not_give_is_dirty() {
        assert!(is_dirty(None));
    }

    // `--literal-pathspecs`: git would read `*` or a leading `:` in a source
    // as a pattern, and match files the build script does not watch.
    #[test]
    fn the_status_query_reads_the_sources_literally() {
        let query = status_query(&["src", "Cargo.toml"]).expect("a query for two sources");

        assert_eq!(
            query.first().map(String::as_str),
            Some("--literal-pathspecs")
        );
        assert!(
            query.ends_with(&["--", "src", "Cargo.toml"].map(String::from)),
            "the sources follow `--`; got {query:?}"
        );
    }

    #[test]
    fn no_sources_ask_for_no_status() {
        assert_eq!(status_query(&[]), None);
    }
}
