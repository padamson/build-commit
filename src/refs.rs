//! Which paths the build script re-runs on, so the build id changes when a
//! checkout, a commit, a tag, the index, or a source could change it.

/// Where HEAD and the refs live under a git directory: what a checkout, a
/// commit, a tag, or a repack writes. [`ref_watches`] reads git's answer
/// for each in this order.
const REF_PATHS: [&str; 5] = ["HEAD", "packed-refs", "reftable", "refs/heads", "refs/tags"];

/// What cargo builds any crate from, in the crate's own directory, and the
/// ignore rules that decide which new files there count.
const CRATE_SOURCES: [&str; 5] = ["Cargo.toml", "Cargo.lock", "build.rs", "src", ".gitignore"];

/// The same at the repository root, for a member of a workspace there.
const ROOT_SOURCES: [&str; 3] = ["Cargo.toml", "Cargo.lock", ".gitignore"];

/// The `git rev-parse` arguments whose answer [`ref_watches`] reads, in
/// the order it reads them: the common directory, then each path HEAD,
/// the refs, the index, the repository's own ignore rules, and the release
/// tag `v<version>` live at, and the branch's ref file unless HEAD is
/// detached (`branch` is `None`). `--git-path` resolves each in a worktree
/// too, relative to the directory git runs in. `reftable` there is the
/// worktree's own stack; branches and tags go to the common directory's,
/// hence `--git-common-dir`.
pub(crate) fn ref_query(version: &str, branch: Option<&str>) -> Vec<String> {
    let mut query = vec!["rev-parse".to_string(), "--git-common-dir".to_string()];
    let release_tag = crate::build_id::release_tag(version);
    let paths = REF_PATHS
        .into_iter()
        .chain(["index", "info/exclude", release_tag.as_str()]);
    for path in paths.chain(branch) {
        query.extend(["--git-path".to_string(), path.to_string()]);
    }
    query
}

/// The paths to re-run on, from git's answer to [`ref_query`]. `None`
/// when the answer is short, which means git did not run. Paths that do
/// not exist are dropped, since cargo re-runs on every build for one.
pub(crate) fn ref_watches(resolved: &[&str], exists: impl Fn(&str) -> bool) -> Option<Vec<String>> {
    let [
        common,
        head,
        packed,
        reftable,
        heads_dir,
        tags_dir,
        index,
        exclude,
        tag_file,
        branch_file @ ..,
    ] = resolved
    else {
        return None;
    };
    let loose_or = |file: &str, dir: &str| {
        if exists(file) {
            file.to_string()
        } else {
            dir.to_string()
        }
    };
    let mut watch = vec![
        head.to_string(),
        packed.to_string(),
        reftable.to_string(),
        format!("{common}/reftable"),
        index.to_string(),
        exclude.to_string(),
        loose_or(tag_file, tags_dir),
    ];
    if let [branch_file] = branch_file {
        watch.push(loose_or(branch_file, heads_dir));
    }
    watch.retain(|path| exists(path));
    watch.sort();
    watch.dedup();
    Some(watch)
}

/// Validate `repo_root`, returning `None` when empty.
pub(crate) fn repo_root(repo_root: &str) -> Option<&str> {
    (!repo_root.is_empty()).then_some(repo_root)
}

/// The top of the repository git reads, as a `repo_root`, from what
/// `git rev-parse --show-cdup` printed: the way up, or nothing at the top.
pub(crate) fn top_level(up: &str) -> &str {
    match up.trim_end_matches('/') {
        "" => ".",
        up => up,
    }
}

/// `path` under `repo_root`, relative to the crate's directory.
pub(crate) fn under_root(repo_root: &str, path: &str) -> String {
    match repo_root.trim_end_matches(['/', '\\']) {
        "." => path.to_string(),
        "" => format!("/{path}"),
        root => format!("{root}/{path}"),
    }
}

/// The paths to re-run on when git did not answer [`ref_query`], named
/// without it: HEAD for the next checkout, and the places a commit or a
/// tag is written, so a build git refused names its commit once git reads
/// the checkout and the next commit lands. In a linked worktree `.git` is
/// a file naming the worktree's directory, and only that file can be named.
pub(crate) fn unread_watches(repo_root: &str, exists: impl Fn(&str) -> bool) -> Vec<String> {
    let git_dir = under_root(repo_root, ".git");
    if !exists(&format!("{git_dir}/HEAD")) {
        return vec![git_dir];
    }
    REF_PATHS
        .map(|path| format!("{git_dir}/{path}"))
        .into_iter()
        .filter(|path| exists(path))
        .collect()
}

/// Every source of the build, relative to the crate's directory: the
/// standard inputs there and at `repo_root`, and what the caller `listed`.
pub(crate) fn all_sources(repo_root: &str, listed: &[&str]) -> Vec<String> {
    let mut sources: Vec<String> = CRATE_SOURCES
        .iter()
        .chain(listed)
        .map(|path| path.to_string())
        .chain(ROOT_SOURCES.map(|path| under_root(repo_root, path)))
        .collect();
    sources.sort();
    sources.dedup();
    sources
}

/// The paths the caller `listed` that do not exist, for a warning. Not a
/// standard source, which a crate can lack and [`all_sources`] adds anyway.
pub(crate) fn missing_sources<'a>(
    repo_root: &str,
    listed: &[&'a str],
    exists: impl Fn(&str) -> bool,
) -> Vec<&'a str> {
    let standard = all_sources(repo_root, &[]);
    listed
        .iter()
        .copied()
        .filter(|path| !exists(path) && !standard.iter().any(|source| source == path))
        .collect()
}

/// The `sources` to re-run on: those that exist, since cargo re-runs on
/// every build for a path that does not.
pub(crate) fn source_watches(sources: &[String], exists: impl Fn(&str) -> bool) -> Vec<&str> {
    sources
        .iter()
        .map(String::as_str)
        .filter(|path| exists(path))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ref_query_asks_for_the_release_tag_and_the_branch() {
        assert_eq!(
            ref_query("0.1.0", Some("refs/heads/main")),
            [
                "rev-parse",
                "--git-common-dir",
                "--git-path",
                "HEAD",
                "--git-path",
                "packed-refs",
                "--git-path",
                "reftable",
                "--git-path",
                "refs/heads",
                "--git-path",
                "refs/tags",
                "--git-path",
                "index",
                "--git-path",
                "info/exclude",
                "--git-path",
                "refs/tags/v0.1.0",
                "--git-path",
                "refs/heads/main",
            ]
        );
    }

    #[test]
    fn a_detached_head_asks_for_no_branch() {
        let query = ref_query("0.1.0", None);
        assert_eq!(query.last().map(String::as_str), Some("refs/tags/v0.1.0"));
    }

    /// git's answer to [`ref_query`] for a repository at `.git`, with HEAD
    /// on `main` unless `detached`, built from the query itself so the two
    /// functions are held to one order.
    fn resolved(detached: bool) -> Vec<String> {
        let branch = (!detached).then_some("refs/heads/main");
        let query = ref_query("0.1.0", branch);
        let mut args = query.iter().skip(1);
        let mut lines = Vec::new();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--git-common-dir" => lines.push(".git".to_string()),
                "--git-path" => lines.push(format!(".git/{}", args.next().unwrap())),
                other => panic!("an argument git's answer has no line for: {other}"),
            }
        }
        lines
    }

    fn watches(resolved: &[String], existing: &[&str]) -> Vec<String> {
        let resolved: Vec<&str> = resolved.iter().map(String::as_str).collect();
        ref_watches(&resolved, |path| existing.contains(&path)).expect("a full answer")
    }

    #[test]
    fn the_loose_release_tag_and_branch_are_watched_as_their_own_files() {
        let existing = [
            ".git/HEAD",
            ".git/packed-refs",
            ".git/refs/heads",
            ".git/refs/tags",
            ".git/refs/tags/v0.1.0",
            ".git/refs/heads/main",
        ];
        assert_eq!(
            watches(&resolved(false), &existing),
            [
                ".git/HEAD",
                ".git/packed-refs",
                ".git/refs/heads/main",
                ".git/refs/tags/v0.1.0",
            ]
        );
    }

    // Before the release tag is made, and once `git gc` packs the branch,
    // the file that changes has no path yet: its directory is what gets
    // written.
    #[test]
    fn an_absent_tag_or_packed_branch_is_watched_through_its_directory() {
        let existing = [
            ".git/HEAD",
            ".git/packed-refs",
            ".git/refs/heads",
            ".git/refs/tags",
        ];
        assert_eq!(
            watches(&resolved(false), &existing),
            [
                ".git/HEAD",
                ".git/packed-refs",
                ".git/refs/heads",
                ".git/refs/tags",
            ]
        );
    }

    #[test]
    fn a_detached_head_watches_no_branch() {
        let existing = [".git/HEAD", ".git/refs/heads", ".git/refs/tags"];
        assert_eq!(
            watches(&resolved(true), &existing),
            [".git/HEAD", ".git/refs/tags"]
        );
    }

    // A reftable repository keeps its refs in `reftable/`, and a linked
    // worktree's branches and tags are in the common directory's stack.
    #[test]
    fn a_reftable_repository_watches_both_stacks() {
        let mut answer = resolved(false);
        answer[0] = ".git-common".to_string();
        answer[3] = ".git/worktrees/wt/reftable".to_string();
        let existing = [
            ".git/HEAD",
            ".git/worktrees/wt/reftable",
            ".git-common/reftable",
        ];
        assert_eq!(
            watches(&answer, &existing),
            [
                ".git-common/reftable",
                ".git/HEAD",
                ".git/worktrees/wt/reftable",
            ]
        );
    }

    // Staging, unstaging, and an ignore rule change what `git status` says
    // of the sources without touching one.
    #[test]
    fn the_index_and_the_local_ignore_rules_are_watched() {
        let existing = [".git/HEAD", ".git/index", ".git/info/exclude"];
        assert_eq!(
            watches(&resolved(true), &existing),
            [".git/HEAD", ".git/index", ".git/info/exclude"]
        );
    }

    // Outside a worktree, a reftable repository's own stack and the common
    // directory's are one path.
    #[test]
    fn one_reftable_stack_is_watched_once() {
        let existing = [".git/HEAD", ".git/reftable"];
        assert_eq!(
            watches(&resolved(true), &existing),
            [".git/HEAD", ".git/reftable"]
        );
    }

    #[test]
    fn a_short_answer_means_git_did_not_run() {
        assert_eq!(ref_watches(&[], |_| true), None);
        let answer = resolved(true);
        let short: Vec<&str> = answer[..8].iter().map(String::as_str).collect();
        assert_eq!(ref_watches(&short, |_| true), None);
    }

    #[test]
    fn an_empty_repo_root_is_refused() {
        assert_eq!(repo_root(""), None);
        assert_eq!(repo_root("../.."), Some("../.."));
    }

    #[test]
    fn the_top_level_is_named_as_a_repo_root() {
        assert_eq!(top_level(""), ".");
        assert_eq!(top_level("../../"), "../..");
    }

    #[test]
    fn under_root_joins_paths_relative_to_the_crate() {
        assert_eq!(under_root(".", ".git"), ".git");
        assert_eq!(under_root("./", ".git"), ".git");
        assert_eq!(under_root(".\\", ".git"), ".git");
        assert_eq!(under_root("..", ".git"), "../.git");
        assert_eq!(under_root("../", ".git/HEAD"), "../.git/HEAD");
        assert_eq!(under_root("..\\", ".git"), "../.git");
        assert_eq!(under_root("../..", ".cargo-ok"), "../../.cargo-ok");
        assert_eq!(under_root("/", ".git"), "/.git");
    }

    #[test]
    fn a_checkout_git_refused_watches_where_a_commit_is_written() {
        let existing = [
            ".git/HEAD",
            ".git/packed-refs",
            ".git/refs/heads",
            ".git/refs/tags",
        ];
        assert_eq!(
            unread_watches(".", |path| existing.contains(&path)),
            existing
        );
    }

    #[test]
    fn a_reftable_checkout_git_refused_watches_its_stack() {
        let existing = [".git/HEAD", ".git/reftable"];
        assert_eq!(
            unread_watches(".", |path| existing.contains(&path)),
            [".git/HEAD", ".git/reftable"]
        );
    }

    #[test]
    fn a_worktree_git_refused_watches_its_dot_git_file() {
        assert_eq!(unread_watches(".", |path| path == ".git"), [".git"]);
    }

    #[test]
    fn a_workspace_member_git_refused_watches_under_repo_root() {
        let existing = ["../../.git/HEAD", "../../.git/refs/heads"];
        assert_eq!(
            unread_watches("../..", |path| existing.contains(&path)),
            existing
        );
    }

    #[test]
    fn a_workspace_member_worktree_git_refused_watches_its_dot_git_file() {
        assert_eq!(
            unread_watches("../..", |path| path == "../../.git"),
            ["../../.git"]
        );
    }

    #[test]
    fn a_crate_at_the_repository_root_has_the_standard_sources() {
        assert_eq!(
            all_sources(".", &[]),
            [".gitignore", "Cargo.lock", "Cargo.toml", "build.rs", "src"]
        );
    }

    #[test]
    fn a_workspace_member_has_the_repository_roots_sources_too() {
        assert_eq!(
            all_sources("../..", &[]),
            [
                "../../.gitignore",
                "../../Cargo.lock",
                "../../Cargo.toml",
                ".gitignore",
                "Cargo.lock",
                "Cargo.toml",
                "build.rs",
                "src",
            ]
        );
    }

    #[test]
    fn a_listed_source_joins_the_standard_ones_once() {
        assert_eq!(
            all_sources(".", &["src", "assets"]),
            [
                ".gitignore",
                "Cargo.lock",
                "Cargo.toml",
                "assets",
                "build.rs",
                "src"
            ]
        );
    }

    // A list written for 0.1.0 names the standard sources itself.
    #[test]
    fn a_listed_source_is_missing_unless_it_exists_or_is_standard() {
        let listed = ["Cargo.lock", "../../.gitignore", "scr", "assets"];

        assert_eq!(
            missing_sources("../..", &listed, |path| path == "assets"),
            ["scr"]
        );
    }

    #[test]
    fn a_source_that_does_not_exist_is_not_watched() {
        assert_eq!(
            source_watches(
                &["src", ".gitignore", "build.rs"].map(String::from),
                |path| path != ".gitignore"
            ),
            ["src", "build.rs"]
        );
    }
}
