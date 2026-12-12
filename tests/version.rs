//! What a consumer's binary prints, built by cargo against a real git
//! repository, with this crate as its build-dependency.

mod common;

use common::{MAIN_RS, Scratch, VERSION};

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

#[test]
fn a_new_file_outside_the_sources_leaves_the_build_clean() {
    let scratch = Scratch::committed();

    std::fs::write(scratch.dir.join("notes.txt"), "").unwrap();

    assert_eq!(
        scratch.id(),
        format!("{VERSION} ({})", scratch.short_head())
    );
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
