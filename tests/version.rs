//! What a consumer's binary prints, built by cargo against a real git
//! repository, with this crate as its build-dependency.

mod common;

use common::{MAIN_RS, Scratch, VERSION};

/// Makes git refuse the checkout the way it does one owned by another
/// user, until a `safe.directory` allows it (git 2.35.2 and later).
const REFUSED: &[(&str, &str)] = &[("GIT_TEST_ASSUME_DIFFERENT_OWNER", "1")];

#[test]
fn a_commit_off_any_tag_prints_its_sha() {
    let scratch = Scratch::committed();

    assert_eq!(
        scratch.id(),
        format!("{VERSION} ({})", scratch.short_head())
    );
}

// The first build has run its script; only a watch on the tag re-runs it.
#[test]
fn a_release_tag_made_after_a_build_prints_the_bare_version() {
    let scratch = Scratch::committed();
    scratch.id();

    scratch.git(&["tag", &format!("v{VERSION}")]);

    assert_eq!(scratch.id(), VERSION);
}

// A git hook exports `GIT_DIR`, and cargo run from the hook hands it on.
#[test]
fn a_git_dir_from_another_repository_is_not_read() {
    let scratch = Scratch::committed();
    let other = scratch.root.join("other");
    std::fs::create_dir(&other).unwrap();
    scratch.git_in(&other, &["init", "--quiet"]);
    scratch.git_in(
        &other,
        &["commit", "--quiet", "--allow-empty", "-m", "theirs"],
    );
    let their_git_dir = other.join(".git");

    let id = scratch.id_with(&[("GIT_DIR", their_git_dir.to_str().unwrap())]);

    assert_eq!(id, format!("{VERSION} ({})", scratch.short_head()));
}

// git refuses `--literal-pathspecs` beside any of these, and a status git
// refuses marks the build dirty.
#[test]
fn a_pathspec_setting_in_the_environment_leaves_a_clean_build_clean() {
    let scratch = Scratch::committed();

    let id = scratch.id_with(&[("GIT_GLOB_PATHSPECS", "1"), ("GIT_ICASE_PATHSPECS", "1")]);

    assert_eq!(id, format!("{VERSION} ({})", scratch.short_head()));
}

// `status.showUntrackedFiles=no` hides them from a status that does not
// ask for them.
#[test]
fn a_new_file_among_the_sources_counts_where_git_hides_untracked_files() {
    let scratch = Scratch::committed();
    std::fs::write(
        scratch.root.join("gitconfig"),
        "[status]\n\tshowUntrackedFiles = no\n",
    )
    .unwrap();

    std::fs::write(scratch.dir.join("src/new.rs"), "").unwrap();

    assert_eq!(
        scratch.id(),
        format!("{VERSION} ({}-dirty)", scratch.short_head())
    );
}

// The fixture lists a source that does not exist, and a watch on a missing
// path re-runs the script on every build. So does a ref watch on one.
#[test]
fn an_untouched_build_does_not_run_the_build_script_again() {
    let scratch = Scratch::committed();
    scratch.id();
    assert_eq!(
        scratch.script_runs(),
        1,
        "precondition: the first build ran it"
    );

    scratch.id();

    assert_eq!(scratch.script_runs(), 1);
}

// The first build has run its script; only a watch on the sources re-runs
// it. Untracked, so a status that skips untracked files misses it too.
#[test]
fn a_new_file_among_the_sources_marks_the_build_dirty() {
    let scratch = Scratch::committed();
    scratch.id();

    std::fs::write(scratch.dir.join("src/new.rs"), "").unwrap();

    assert_eq!(
        scratch.id(),
        format!("{VERSION} ({}-dirty)", scratch.short_head())
    );
}

// A source the consumer lists, beside the ones `emit` adds.
#[test]
fn an_edit_to_a_listed_source_marks_the_build_dirty() {
    let scratch = Scratch::committed();
    scratch.id();

    std::fs::write(scratch.dir.join("assets/notice.txt"), "edited\n").unwrap();

    assert_eq!(
        scratch.id(),
        format!("{VERSION} ({}-dirty)", scratch.short_head())
    );
}

#[test]
fn a_new_file_outside_the_sources_leaves_the_build_clean() {
    let scratch = Scratch::committed();

    std::fs::write(scratch.dir.join("notes.txt"), "").unwrap();

    assert_eq!(
        scratch.id(),
        format!("{VERSION} ({})", scratch.short_head())
    );
}

// A ZIP download, or a crate copied out of its repository.
#[test]
fn a_tree_with_no_git_says_the_commit_is_unknown() {
    let scratch = Scratch::new("crate");

    assert_eq!(scratch.id(), format!("{VERSION} (commit unknown)"));
}

// git run in a crate with no `.git` of its own walks up, to a project that
// vendors it or a home directory under git, and names that one's HEAD.
#[test]
fn a_crate_inside_another_repository_says_the_commit_is_unknown() {
    let scratch = Scratch::new("outer/inner");
    scratch.commit_outer();

    assert_eq!(scratch.id(), format!("{VERSION} (commit unknown)"));
}

// git skips a `.git` that is not a repository and walks up the same way.
#[test]
fn a_dot_git_that_is_no_repository_does_not_name_the_commit_around_it() {
    let scratch = Scratch::new("outer/inner");
    scratch.commit_outer();
    std::fs::create_dir(scratch.dir.join(".git")).unwrap();

    assert_eq!(scratch.id(), format!("{VERSION} (commit unknown)"));
}

// With no commit to name, the script watches only the sources, so the
// first edit after a `git init` looks again.
#[test]
fn a_tree_built_before_git_init_names_its_commit_at_the_next_edit() {
    let scratch = Scratch::new("crate");
    assert_eq!(
        scratch.id(),
        format!("{VERSION} (commit unknown)"),
        "precondition: the first build had no commit to name"
    );
    scratch.git(&["init", "--quiet"]);
    scratch.commit_all();

    std::fs::write(
        scratch.dir.join("src/main.rs"),
        format!("{MAIN_RS}// edited\n"),
    )
    .unwrap();

    assert_eq!(
        scratch.id(),
        format!("{VERSION} ({}-dirty)", scratch.short_head())
    );
}

// With no watch at all, cargo re-runs the script on a change to any file
// in the package; a watch on a path that does not exist (`.git`, here)
// re-runs it on every build.
#[test]
fn a_file_outside_the_sources_of_a_tree_with_no_git_does_not_run_the_script_again() {
    let scratch = Scratch::new("crate");
    scratch.id();
    assert_eq!(
        scratch.script_runs(),
        1,
        "precondition: the first build ran it"
    );

    std::fs::write(scratch.dir.join("notes.txt"), "").unwrap();
    scratch.id();

    assert_eq!(scratch.script_runs(), 1);
}

// The variable `REFUSED` sets is not watched, so a watch the script names
// without git is what re-runs it.
#[test]
fn a_build_git_refused_names_the_commit_after_the_next_one() {
    let scratch = Scratch::committed();
    assert_eq!(
        scratch.id_with(REFUSED),
        format!("{VERSION} (commit unknown)"),
        "precondition: git refused the first build"
    );

    scratch.git(&[
        "commit",
        "--quiet",
        "--allow-empty",
        "-m",
        "the next commit",
    ]);

    assert_eq!(
        scratch.id(),
        format!("{VERSION} ({})", scratch.short_head())
    );
}

// The watches named without git, like any others, re-run the script only
// when what they name changes.
#[test]
fn an_untouched_build_git_refused_does_not_run_the_script_again() {
    let scratch = Scratch::committed();
    scratch.id_with(REFUSED);
    assert_eq!(
        scratch.script_runs(),
        1,
        "precondition: the first build ran it"
    );

    scratch.id_with(REFUSED);

    assert_eq!(scratch.script_runs(), 1);
}

// git's refusal runs over several lines, and the command that fixes it
// (`git config --global --add safe.directory ...`) is on the last. cargo
// reads a build script's output a line at a time, so a reason left on
// several lines loses that command.
#[test]
fn a_build_git_refused_warns_with_the_fix_git_gives() {
    let scratch = Scratch::committed();

    let warnings = scratch.build_warnings_with(REFUSED);

    assert!(
        warnings.iter().any(|line| line.contains("safe.directory")),
        "a warning carries git's fix; got {warnings:#?}"
    );
}

// A `git` that fails stands in for one missing from PATH. Nothing in the
// checkout changes between the builds, so only a watch on PATH re-runs the
// script. A shell script is not a program Windows runs as `git`.
#[cfg(unix)]
#[test]
fn a_build_without_git_names_the_commit_once_git_is_on_path() {
    let scratch = Scratch::committed();
    let path = scratch.path_with_failing_git();
    assert_eq!(
        scratch.id_with(&[("PATH", &path)]),
        format!("{VERSION} (commit unknown)"),
        "precondition: the first build had no git"
    );

    let id = scratch.id();

    assert_eq!(id, format!("{VERSION} ({})", scratch.short_head()));
}

// Unstaging moves only the index: no source and no ref changes.
#[test]
fn the_dirty_mark_goes_when_a_staged_edit_is_unstaged() {
    let scratch = Scratch::committed();
    let main_rs = scratch.dir.join("src/main.rs");
    std::fs::write(&main_rs, format!("{MAIN_RS}// edited\n")).unwrap();
    scratch.git(&["add", "src/main.rs"]);
    std::fs::write(&main_rs, MAIN_RS).unwrap();
    let sha = scratch.short_head();
    assert_eq!(
        scratch.id(),
        format!("{VERSION} ({sha}-dirty)"),
        "precondition: the clean id below proves nothing unless this build was dirty"
    );

    scratch.git(&["restore", "--staged", "src/main.rs"]);

    assert_eq!(scratch.id(), format!("{VERSION} ({sha})"));
}

#[test]
fn a_packaged_copy_inside_another_repository_prints_the_bare_version() {
    let scratch = Scratch::new("outer/inner");
    scratch.commit_outer();
    std::fs::write(scratch.dir.join(".cargo_vcs_info.json"), "{}\n").unwrap();

    assert_eq!(scratch.id(), VERSION);
}

// With no watch at all, cargo re-runs the script on any file in the package.
#[test]
fn an_untouched_packaged_copy_does_not_run_the_build_script_again() {
    let scratch = Scratch::new("crate");
    std::fs::write(scratch.dir.join(".cargo_vcs_info.json"), "{}\n").unwrap();
    scratch.id();
    assert_eq!(
        scratch.script_runs(),
        1,
        "precondition: the first build ran it"
    );

    std::fs::write(scratch.dir.join("notes.txt"), "").unwrap();
    scratch.id();

    assert_eq!(scratch.script_runs(), 1);
}

// `cargo install --git <url> --tag v<version>` checks out with no local tags,
// marks the checkout with `.cargo-ok`, and keeps the tag in its local `origin`.
#[test]
fn a_cargo_git_checkout_reads_the_release_tag_from_origin() {
    let origin = Scratch::committed();
    origin.git(&["tag", "-a", &format!("v{VERSION}"), "-m", "release"]);
    let checkout = Scratch::cloned_without_tags(&origin.dir);
    assert_eq!(
        checkout.git(&["tag"]),
        "",
        "precondition: the checkout has no local tags"
    );
    std::fs::write(checkout.dir.join(".cargo-ok"), "").unwrap();

    assert_eq!(checkout.id(), VERSION);
}

// Without `.cargo-ok`, `origin` may be across the network, so the script must
// not ask it for tags.
#[test]
fn a_checkout_without_cargo_ok_does_not_read_origin_tags() {
    let origin = Scratch::committed();
    origin.git(&["tag", "-a", &format!("v{VERSION}"), "-m", "release"]);
    let checkout = Scratch::cloned_without_tags(&origin.dir);
    assert_eq!(
        checkout.git(&["tag"]),
        "",
        "precondition: the checkout has no local tags"
    );

    assert_eq!(
        checkout.id(),
        format!("{VERSION} ({})", checkout.short_head())
    );
}

// If cargo's local db is gone, `ls-remote` fails; the build must keep the sha
// rather than failing the build or passing for the release.
#[test]
fn a_cargo_git_checkout_whose_origin_is_gone_prints_its_sha() {
    let origin = Scratch::committed();
    origin.git(&["tag", "-a", &format!("v{VERSION}"), "-m", "release"]);
    let checkout = Scratch::cloned_without_tags(&origin.dir);
    std::fs::write(checkout.dir.join(".cargo-ok"), "").unwrap();
    drop(origin);

    assert_eq!(
        checkout.id(),
        format!("{VERSION} ({})", checkout.short_head())
    );
}

// Even with `.cargo-ok` present, a non-local `origin` must be refused by git's
// protocol restriction rather than reaching over the network.
#[test]
fn a_cargo_git_checkout_refuses_a_non_local_origin() {
    let scratch = Scratch::committed();
    scratch.git(&[
        "remote",
        "add",
        "origin",
        "https://example.invalid/repo.git",
    ]);
    std::fs::write(scratch.dir.join(".cargo-ok"), "").unwrap();

    assert_eq!(
        scratch.id(),
        format!("{VERSION} ({})", scratch.short_head())
    );
}

#[test]
fn a_workspace_member_prints_its_commit() {
    let ws = Scratch::workspace_member();

    assert_eq!(ws.id(), format!("{VERSION} ({})", ws.short_head()));
}

#[test]
fn a_workspace_member_prints_the_bare_version_at_the_release_tag() {
    let ws = Scratch::workspace_member();
    ws.id();

    ws.git(&["tag", &format!("v{VERSION}")]);

    assert_eq!(ws.id(), VERSION);
}

#[test]
fn a_workspace_member_marks_an_edit_in_the_workspace_root_dirty() {
    let ws = Scratch::workspace_member();
    ws.id();

    let manifest = ws.repo.join("Cargo.toml");
    let current = std::fs::read_to_string(&manifest).unwrap();
    std::fs::write(&manifest, format!("{current}\n# edited\n")).unwrap();

    assert_eq!(ws.id(), format!("{VERSION} ({}-dirty)", ws.short_head()));
}

#[test]
fn a_workspace_member_marks_an_edit_in_its_own_directory_dirty() {
    let ws = Scratch::workspace_member();
    ws.id();

    std::fs::write(ws.dir.join("src/new.rs"), "").unwrap();

    assert_eq!(ws.id(), format!("{VERSION} ({}-dirty)", ws.short_head()));
}

// In a workspace checked out by `cargo install --git --tag`, `.cargo-ok` sits
// at the checkout root (`repo_root`), not in each member crate.
#[test]
fn a_workspace_member_in_a_cargo_git_checkout_reads_the_release_tag_from_origin() {
    let origin = Scratch::workspace_member();
    origin.git(&["tag", "-a", &format!("v{VERSION}"), "-m", "release"]);
    let checkout = Scratch::cloned_without_tags_at(&origin.repo, "crates/cli");
    assert_eq!(
        checkout.git(&["tag"]),
        "",
        "precondition: the checkout has no local tags"
    );
    std::fs::write(checkout.repo.join(".cargo-ok"), "").unwrap();

    assert_eq!(checkout.id(), VERSION);
}

#[test]
fn a_workspace_member_with_a_non_repository_dot_git_at_repo_root_says_commit_unknown() {
    let ws = Scratch::new_workspace("outer/ws");
    ws.commit_outer();
    std::fs::create_dir(ws.repo.join(".git")).unwrap();

    assert_eq!(ws.id(), format!("{VERSION} (commit unknown)"));
}

#[test]
fn a_workspace_member_git_refused_names_the_commit_after_the_next_one() {
    let ws = Scratch::workspace_member();
    assert_eq!(
        ws.id_with(REFUSED),
        format!("{VERSION} (commit unknown)"),
        "precondition: git refused the first build"
    );

    ws.git(&[
        "commit",
        "--quiet",
        "--allow-empty",
        "-m",
        "the next commit",
    ]);

    assert_eq!(ws.id(), format!("{VERSION} ({})", ws.short_head()));
}

// A submodule, or a clone inside the workspace. git runs in the crate's
// directory and reads the inner repository, where the sources at the
// workspace root are out of its reach, so every build is dirty.
#[test]
fn a_member_in_its_own_repository_warns_with_the_repo_root_to_set() {
    let ws = Scratch::new_workspace("ws");
    ws.git_in(&ws.repo, &["init", "--quiet"]);
    ws.git(&["init", "--quiet"]);
    ws.git(&["add", "--all"]);
    ws.git(&["commit", "--quiet", "--message", "a commit"]);

    let warnings = ws.build_warnings_with(&[]);

    assert!(
        warnings
            .iter()
            .any(|line| line.contains("set repo_root to \".\"")),
        "a warning names the repo_root to set; got {warnings:#?}"
    );
}

#[test]
fn a_workspace_member_builds_without_a_warning() {
    let ws = Scratch::workspace_member();

    assert_eq!(ws.build_warnings_with(&[]), Vec::<String>::new());
}

// The fixture lists `.cargo/config.toml` and never writes it. A typo in a
// path looks the same, and leaves the real one out of the sources.
#[test]
fn a_listed_source_that_does_not_exist_is_named_in_a_warning() {
    let scratch = Scratch::committed();

    let warnings = scratch.build_warnings_with(&[]);

    assert!(
        warnings
            .iter()
            .any(|line| line.contains("\".cargo/config.toml\"")),
        "a warning names the missing path; got {warnings:#?}"
    );
}

// `cargo package` can leave out a file only the repository needs.
#[test]
fn a_packaged_copy_does_not_warn_of_a_missing_source() {
    let scratch = Scratch::new("crate");
    std::fs::write(scratch.dir.join(".cargo_vcs_info.json"), "{}\n").unwrap();

    assert_eq!(scratch.build_warnings_with(&[]), Vec::<String>::new());
}
