// Shared fixtures for the integration tests. One copy here, so every test
// builds the same fixture; a helper duplicated across test files drifts,
// and each drift is a flake.
//
// Not every test file uses every helper, and each file is its own crate.
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::TempDir;

#[path = "../../src/git_location.rs"]
mod git_location;

/// The version the scratch consumer declares. Not this crate's own
/// version, so a build script that reads build-commit's version where it
/// should read the consumer's prints the wrong one.
pub const VERSION: &str = "3.1.4";

pub const MAIN_RS: &str =
    "fn main() {\n    println!(\"{}\", env!(\"CRATE_VERSION_WITH_BUILD\"));\n}\n";

// `.cargo/config.toml` is a source the fixture never writes. The log line
// counts the script's runs, outside the crate so that git does not see it.
const BUILD_RS: &str = r#"fn main() {
    build_commit::emit(&build_commit::Options {
        sources: &["Cargo.toml", "Cargo.lock", "build.rs", "src", ".gitignore", ".cargo/config.toml"],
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
        fs::write(root.join("gitconfig"), "").unwrap();
        let scratch = Self {
            _tmp: tmp,
            root,
            dir,
        };
        scratch.cargo(&["generate-lockfile", "--offline"], &[]);
        scratch
    }

    /// The same consumer as a git repository with everything committed.
    pub fn committed() -> Self {
        let scratch = Self::new("crate");
        scratch.git(&["init", "--quiet"]);
        scratch.commit_all();
        scratch
    }

    pub fn commit_all(&self) {
        self.git(&["add", "--all"]);
        self.git(&["commit", "--quiet", "--message", "a commit"]);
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
    fn cargo(&self, args: &[&str], env: &[(&str, &str)]) -> String {
        let mut cargo = Command::new(env!("CARGO"));
        self.isolate(&mut cargo);
        cargo.env("SCRATCH_RUN_LOG", self.run_log());
        cargo.envs(env.iter().copied());
        stdout_of(cargo.current_dir(&self.dir).args(args), "cargo", args)
    }

    /// What the consumer's binary prints, after a build with `env` added.
    pub fn id_with(&self, env: &[(&str, &str)]) -> String {
        self.cargo(&["run", "--quiet", "--offline"], env)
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
    let out = command
        .output()
        .unwrap_or_else(|e| panic!("run {program} {args:?}: {e}"));
    assert!(
        out.status.success(),
        "{program} {args:?} failed; stderr:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}
