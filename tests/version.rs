//! What a consumer's binary prints, built by cargo against a real git
//! repository, with this crate as its build-dependency.

mod common;

use common::{Scratch, VERSION};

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
