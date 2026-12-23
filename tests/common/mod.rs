// Shared fixtures for the integration tests. One copy here, so every test
// builds the same fixture; a helper duplicated across test files drifts,
// and each drift is a flake.
//
// Not every test file uses every helper, and each file is its own crate.
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tempfile::TempDir;

#[path = "../../src/git_location.rs"]
mod git_location;

/// The version the scratch consumer declares. Not this crate's own
/// version, so a build script that reads build-commit's version where it
/// should read the consumer's prints the wrong one.
pub const VERSION: &str = "3.1.4";

pub const MAIN_RS: &str =
    "fn main() {\n    println!(\"{}\", env!(\"CRATE_VERSION_WITH_BUILD\"));\n}\n";

// Lists only what `emit` does not add. `.cargo/config.toml` is a source the
// fixture never writes. The log line counts the script's runs, outside the
// crate so that git does not see it.
const BUILD_RS: &str = r#"fn main() {
    build_commit::emit(&build_commit::Options {
        sources: &["assets", ".cargo/config.toml"],
        repo_root: ".",
        env_name: "CRATE_VERSION_WITH_BUILD",
    });
    use std::io::Write;
    let log = std::env::var_os("SCRATCH_RUN_LOG").expect("the fixture sets SCRATCH_RUN_LOG");
    let mut log = std::fs::OpenOptions::new().create(true).append(true).open(log).unwrap();
    writeln!(log, "ran").unwrap();
}
"#;

const WORKSPACE_MEMBER_BUILD_RS: &str = r#"fn main() {
    build_commit::emit(&build_commit::Options {
        sources: &[],
        repo_root: "../..",
        env_name: "CRATE_VERSION_WITH_BUILD",
    });
    use std::io::Write;
    let log = std::env::var_os("SCRATCH_RUN_LOG").expect("the fixture sets SCRATCH_RUN_LOG");
    let mut log = std::fs::OpenOptions::new().create(true).append(true).open(log).unwrap();
    writeln!(log, "ran").unwrap();
}
"#;

/// A consumer crate in a temporary directory, with this crate as a
/// build-dependency by path, whose binary prints the id its build script
/// emitted. cargo builds it, so a test sees what `emit` does with a real
/// git and a real cargo.
pub struct Scratch {
    _tmp: TempDir,
    pub root: PathBuf,
    pub repo: PathBuf,
    pub dir: PathBuf,
}

impl Scratch {
    /// A consumer at `subdir` of a new temporary directory, not yet in git.
    pub fn new(subdir: &str) -> Self {
        let tmp = tempfile::tempdir().expect("a temporary directory");
        let root = tmp.path().to_path_buf();
        let dir = root.join(subdir);
        fs::create_dir_all(dir.join("src")).unwrap();
        // A TOML literal string, so a Windows path's backslashes are not
        // read as escapes. Its own `[workspace]`, so cargo does not look
        // for one above it.
        let ours = Path::new(env!("CARGO_MANIFEST_DIR"));
        fs::write(
            dir.join("Cargo.toml"),
            format!(
                "[package]\nname = \"scratch\"\nversion = \"{VERSION}\"\nedition = \"2024\"\n\n\
                 [build-dependencies]\nbuild-commit = {{ path = '{}' }}\n\n[workspace]\n",
                ours.display()
            ),
        )
        .unwrap();
        fs::write(dir.join("build.rs"), BUILD_RS).unwrap();
        fs::write(dir.join("src/main.rs"), MAIN_RS).unwrap();
        fs::write(dir.join(".gitignore"), "/target\n").unwrap();
        fs::create_dir(dir.join("assets")).unwrap();
        fs::write(dir.join("assets/notice.txt"), "a notice\n").unwrap();
        fs::write(root.join("gitconfig"), "").unwrap();
        let scratch = Self {
            _tmp: tmp,
            root,
            repo: dir.clone(),
            dir,
        };
        scratch.cargo(&["generate-lockfile", "--offline"], &[]);
        scratch
    }

    /// A workspace at `subdir` with a member crate at `<subdir>/crates/cli`,
    /// not yet in git.
    pub fn new_workspace(subdir: &str) -> Self {
        let tmp = tempfile::tempdir().expect("a temporary directory");
        let root = tmp.path().to_path_buf();
        let repo = root.join(subdir);
        let dir = repo.join("crates/cli");
        fs::create_dir_all(dir.join("src")).unwrap();
        let ours = Path::new(env!("CARGO_MANIFEST_DIR"));
        fs::write(
            repo.join("Cargo.toml"),
            "[workspace]\nresolver = \"3\"\nmembers = [\"crates/cli\"]\n",
        )
        .unwrap();
        fs::write(
            dir.join("Cargo.toml"),
            format!(
                "[package]\nname = \"scratch\"\nversion = \"{VERSION}\"\nedition = \"2024\"\n\n\
                 [build-dependencies]\nbuild-commit = {{ path = '{}' }}\n",
                ours.display()
            ),
        )
        .unwrap();
        fs::write(dir.join("build.rs"), WORKSPACE_MEMBER_BUILD_RS).unwrap();
        fs::write(dir.join("src/main.rs"), MAIN_RS).unwrap();
        fs::write(repo.join(".gitignore"), "/target\n").unwrap();
        fs::write(root.join("gitconfig"), "").unwrap();
        let scratch = Self {
            _tmp: tmp,
            root,
            repo,
            dir,
        };
        scratch.cargo(&["generate-lockfile", "--offline"], &[]);
        scratch
    }

    /// A workspace member at `ws/crates/cli`, with the workspace committed in git.
    pub fn workspace_member() -> Self {
        let scratch = Self::new_workspace("ws");
        scratch.git_in(&scratch.repo, &["init", "--quiet"]);
        scratch.commit_all();
        scratch
    }

    /// The same consumer as a git repository with everything committed.
    pub fn committed() -> Self {
        let scratch = Self::new("crate");
        scratch.git(&["init", "--quiet"]);
        scratch.commit_all();
        scratch
    }

    /// A consumer cloned from `origin` with no local tags, matching what
    /// `cargo install --git --tag` checks out from cargo's local copy.
    /// `member` is `""` for a root crate or `"crates/cli"` for a workspace member.
    pub fn cloned_without_tags_at(origin: &Path, member: &str) -> Self {
        let tmp = tempfile::tempdir().expect("a temporary directory");
        let root = tmp.path().to_path_buf();
        let repo = root.join("checkout");
        let dir = if member.is_empty() {
            repo.clone()
        } else {
            repo.join(member)
        };
        fs::write(root.join("gitconfig"), "").unwrap();
        let scratch = Self {
            _tmp: tmp,
            root,
            repo,
            dir,
        };
        scratch.git_in(
            &scratch.root,
            &[
                "clone",
                "--quiet",
                "--no-tags",
                origin.to_str().expect("UTF-8 temp path"),
                scratch.repo.to_str().expect("UTF-8 temp path"),
            ],
        );
        scratch
    }

    pub fn cloned_without_tags(origin: &Path) -> Self {
        Self::cloned_without_tags_at(origin, "")
    }

    pub fn commit_all(&self) {
        self.commit_all_in(&self.repo);
    }

    fn commit_all_in(&self, dir: &Path) {
        self.git_in(dir, &["add", "--all"]);
        self.git_in(dir, &["commit", "--quiet", "--message", "a commit"]);
    }

    /// Make the directory around the consumer (or workspace) a repository with
    /// it committed in it. For a consumer made with `Scratch::new("<outer>/<name>")`
    /// or `Scratch::new_workspace("<outer>/<ws>")`.
    pub fn commit_outer(&self) {
        let outer = self.repo.parent().expect("a directory around the repo");
        assert_ne!(
            outer, self.root,
            "the consumer needs a directory of its own around it"
        );
        self.git_in(outer, &["init", "--quiet"]);
        self.commit_all_in(outer);
    }

    /// This process's PATH with a `git` that always fails ahead of it.
    #[cfg(unix)]
    pub fn path_with_failing_git(&self) -> String {
        use std::os::unix::fs::PermissionsExt;

        let bin = self.root.join("failing-git");
        fs::create_dir(&bin).unwrap();
        let git = bin.join("git");
        fs::write(&git, "#!/bin/sh\nexit 1\n").unwrap();
        fs::set_permissions(&git, fs::Permissions::from_mode(0o755)).unwrap();
        let path = std::env::var_os("PATH").expect("the test runs with a PATH");
        let paths = std::iter::once(bin).chain(std::env::split_paths(&path));
        std::env::join_paths(paths)
            .unwrap()
            .into_string()
            .expect("a PATH that is UTF-8")
    }

    /// The developer's and the machine's git configuration are left out:
    /// a `safe.directory` or `column.ui` there would change what git says.
    fn isolate(&self, command: &mut Command) {
        command
            .env("GIT_CONFIG_GLOBAL", self.root.join("gitconfig"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "A Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
            .env("GIT_COMMITTER_NAME", "A Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
            .env_remove("CARGO_TARGET_DIR");
    }

    pub fn git(&self, args: &[&str]) -> String {
        self.git_in(&self.dir, args)
    }

    pub fn git_in(&self, dir: &Path, args: &[&str]) -> String {
        let mut git = Command::new("git");
        git_location::clear_git_location(&mut git);
        self.isolate(&mut git);
        stdout_of(git.current_dir(dir).args(args), "git", args)
    }

    /// cargo keeps the git variables it was started with, as it does when
    /// a git hook runs it.
    fn cargo(&self, args: &[&str], env: &[(&str, &str)]) -> Output {
        let mut cargo = Command::new(env!("CARGO"));
        self.isolate(&mut cargo);
        // CI sets `CARGO_TERM_COLOR=always`, which puts escape codes ahead
        // of the `warning:` lines `build_warnings_with` reads.
        cargo.env("CARGO_TERM_COLOR", "never");
        cargo.env("SCRATCH_RUN_LOG", self.run_log());
        cargo.envs(env.iter().copied());
        succeeded(cargo.current_dir(&self.dir).args(args), "cargo", args)
    }

    /// The lines cargo prints for the warnings of the consumer's build
    /// script, after a build with `env` added.
    pub fn build_warnings_with(&self, env: &[(&str, &str)]) -> Vec<String> {
        let out = self.cargo(&["build", "--offline"], env);
        String::from_utf8_lossy(&out.stderr)
            .lines()
            .filter(|line| line.starts_with("warning: scratch@"))
            .map(str::to_string)
            .collect()
    }

    /// What the consumer's binary prints, after a build with `env` added.
    pub fn id_with(&self, env: &[(&str, &str)]) -> String {
        trimmed_stdout(&self.cargo(&["run", "--quiet", "--offline"], env))
    }

    pub fn id(&self) -> String {
        self.id_with(&[])
    }

    /// How many times the consumer's build script has run.
    pub fn script_runs(&self) -> usize {
        match fs::read_to_string(self.run_log()) {
            Ok(log) => log.lines().count(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => 0,
            Err(e) => panic!("read {}: {e}", self.run_log().display()),
        }
    }

    fn run_log(&self) -> PathBuf {
        self.root.join("script-runs.log")
    }

    pub fn short_head(&self) -> String {
        self.git(&["rev-parse", "--short", "HEAD"])
    }
}

fn stdout_of(command: &mut Command, program: &str, args: &[&str]) -> String {
    trimmed_stdout(&succeeded(command, program, args))
}

fn trimmed_stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn succeeded(command: &mut Command, program: &str, args: &[&str]) -> Output {
    let out = command
        .output()
        .unwrap_or_else(|e| panic!("run {program} {args:?}: {e}"));
    assert!(
        out.status.success(),
        "{program} {args:?} failed; stderr:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    out
}
