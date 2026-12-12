# Setup Checklist

After creating a repo from this template, complete these steps.

## Automated (already in the template)

- [x] GitHub Actions CI: test, security, release workflows, a daily advisory monitor
- [x] Dependabot: weekly cargo and GitHub Actions updates, auto-merged behind the required checks
- [x] Pre-commit hooks via prek
- [x] cargo-deny configuration (the one advisory ignore list)
- [x] Tracked Claude Code sandbox settings (`.claude/settings.json`)
- [x] An agent skill scaffold under `skills/` (hidden from installers until you ship it), with its version guard
- [x] CHANGELOG scaffold
- [x] CLAUDE.md with development commands

## Search and replace

- [ ] Replace `my-project` with your project name in `Cargo.toml`, `README.md`, and `CLAUDE.md`
- [ ] Replace `OWNER/REPO` with your GitHub path in `Cargo.toml` and `CHANGELOG.md`
- [ ] Replace `Your Name` with your name in `Cargo.toml`, and `Paul Adamson` in `LICENSE-MIT`
- [ ] Decide about `skills/my-project`: ship it under your crate's name, or delete it (see "Agent skill" below)
- [ ] Update `description`, `categories`, and `keywords` in `Cargo.toml`
- [ ] Update `README.md` with your project description and usage
- [ ] Update `CLAUDE.md` with project-specific context
- [ ] Strip `<!-- Template users: ... -->` and similar meta-comments from `README.md` and `CLAUDE.md` after the placeholder substitutions

## GitHub settings

`scripts/github-settings.sh` sets the repository settings no file in the
tree can carry, and reports what it could not set. Run it from your own
terminal. In a Claude Code session every `gh` call inside it runs
sandboxed and fails, on purpose: these are admin changes to the repo, so
a session does not get to make them. It needs admin on the repo and a
`gh` token with the `repo` scope (`gh auth login`'s default); no extra
scope.

```bash
./scripts/github-settings.sh              # report, change nothing
./scripts/github-settings.sh --apply      # set whatever is off
./scripts/github-settings.sh --apply \
    --app-client-id <id> --app-key <app>.private-key.pem
                                          # also write the merge App's secrets
```

It prints one line per setting: `ok`, `set` (changed by this run),
`DRIFT`, `FAILED`, `UNREAD` (`gh` could not read it, so never counted as
drift), or `manual` (no API it can use). It exits 0 when nothing is
`DRIFT`, `FAILED` or `UNREAD`.

- [ ] **Create the merge App** (one App serves every repo you own; skip
  this if you have it). **Settings > Developer settings > GitHub Apps >
  New GitHub App**: any name and homepage URL, webhook off, and repository
  permissions **Contents**, **Pull requests** and **Workflows** set to
  read and write. Workflows is there because Dependabot's actions bumps
  edit files under `.github/workflows/`. Note the **Client ID**.
- [ ] **Install the App** on this repo: the App's page > **Install App** >
  your account > **Only select repositories**. Then, on the App's page,
  generate a new private key and save the `.pem`. A key belongs to the
  App, not to a repo, and mints tokens for every repo the App is installed
  on.
- [ ] **Run the script with `--apply` and the App's flags**, then once
  more with no flags. A pass is exit 0 with only `ok` and `manual` lines.
- [ ] **Turn on Dependabot malware alerts**, which the script cannot
  reach: **Settings > Security and quality > Advanced Security >
  Dependabot > Malware alerts**.
- [ ] **Delete the local `.pem`** once the secret is set. Don't delete the
  key on the App's page: every other repo the App is installed on holds
  that key as its secret, and deleting it breaks auto-merge in all of
  them. An App holds several keys at once, so generating one for each repo
  you set up means you never need an old `.pem` back. To retire a key on purpose, set the new one as the secret in every repo
  first (the script with `--apply` and the App's flags writes the secrets
  even when they exist), then delete the old one.
- [ ] **Never add the App to the branch protection bypass list.** Its
  merges would then skip the required checks.
- [ ] **Prove it.** With Dependabot security updates on and an advisory
  open, a PR arrives right away, since security updates ignore the
  cooldown; otherwise wait for the weekly run. The merged PR's
  `merged_by` should be the App's bot, and its merge commit should have
  the full set of push runs on `main`.

Rerun the script with `--apply` after any change to the required checks
or the release tags: deleting the seed skill (it requires `Skill version
guard` only while `skills/` exists), or adding a per-crate tag prefix to
`release.yml` after converting to a workspace (it reads the patterns from
that file). Deleting `dependabot-auto-merge.yml` (for the self-gating
variant, say) is one too, and there the rerun comes first, from the
branch that deletes it: that PR never runs the hold or the turn-off, both
required, so it would wait on them forever.

The rest of this section is what the script sets and why. The script
holds the values, so a change to them (a required check added or renamed)
is made there; if this section and the script disagree, the script is what
GitHub gets.

### Branch protection on `main`

**Every job that checks the change is required.** The required checks
are the entire merge gate for Dependabot: `dependabot-auto-merge.yml` enables
auto-merge on every Dependabot PR, and it merges the moment these are
green. The push run on `main` afterwards tests the merged tree but cannot
stop the merge. A job left off this list (Supply Chain Review is the
classic omission) means a bump merges with that job red.

- `MSRV Check` — cheap; catches accidental use of post-MSRV features
- `Lint` — fmt, clippy, doctest, cargo doc (ubuntu-only)
- `Test on ubuntu-latest`, `Test on macos-latest`, `Test on windows-latest`
- `supply-chain / License & Dependency Check`, `supply-chain / Supply Chain Review`
- `mutation / Mutation Testing (diff)`, `Skill version guard`
- `Hold a PR that edits this workflow`, `Turn off auto-merge on a held PR`

The `supply-chain /` and `mutation /` prefixes are the calling jobs in
`security.yml`; the jobs themselves live in `padamson/rust-ci-workflows`.
`semver-preview / Semver preview` stays off the list. It is the early
warning for the release's semver gate, and on 0.x a deliberate breaking change turns it
red until the release that bumps the version, which would block every
merge in between.

The last two are `dependabot-auto-merge.yml`'s hold and turn-off.
Required, they block the merge until they report on the PR's head, so a
PR armed at an earlier push cannot merge first, and a red one blocks it
until you merge by hand (Dependabot auto-merge, below). Each is skipped,
which passes, on any PR Dependabot did not open, and the script requires
them only while the workflow exists. Its third job, `Enable auto-merge`,
stays off: it goes red until the merge App is set up.

**"Require branches to be up to date" stays off** (`strict: false`).
With it on, the second green Dependabot PR of the week is stale the moment
the first merges, auto-merge never updates branches, and Dependabot only
rebases on a conflict, so PRs sit blocked until someone clicks "update
branch" and every rebase re-runs CI. Off, each green PR merges once. The
residual risk (two green PRs that conflict semantically without
conflicting in git) is negligible for Dependabot: cargo PRs always collide
on `Cargo.lock` and get rebased and re-tested, and an actions bump beside
a cargo bump touches disjoint files.

**Protection waits until every required check has reported on `main`.**
A required check that never reports holds every PR forever. The script
looks at the newest commit that a push to `main` ran CI on, which is not
always HEAD: a `[skip ci]` commit runs nothing, and a scheduled run on
HEAD runs only some of the jobs. Any required check missing there is
reported on a line of its own, and `--apply` refuses to protect `main`
until none is. On a fresh repo the initial push's runs already satisfy
it, so protection can go on at once. The hold and the turn-off are
exempt, since they run only on pull requests and never report on
`main`. The script checks their names against the workflow's jobs
instead, since a renamed job would leave a required check that nothing
reports.

### Release-tag ruleset

A tag ruleset named `release tags` restricts creation, update and
deletion of release tags, with the Repository admin role as the only
bypass. The merge App's token can push a tag, a tag pushed with it starts
`release.yml` (one pushed with `GITHUB_TOKEN` would not), and the release
publishes through Trusted Publishing, so without the ruleset a leaked App
key could release any commit by tagging it. It covers every pattern under
`on.push.tags` in `release.yml`. Your own `git push origin main --tags`
still works through the admin bypass.

### Release environment

`release.yml`'s publish job runs in an environment named `release`, and
the script lets only tags matching `on.push.tags` deploy to it (no
branches). The crates.io trusted publisher checks the repository and the
workflow's filename, not the ref a run came from, and the App's Workflows
permission lets it push a branch carrying its own `release.yml`, one that
runs on that push or on a tag the ruleset does not cover. Without the
environment, that run could mint a publish token. With it, the run either
names the environment and its deployment policy refuses it, or leaves the
environment out and gets a token crates.io refuses, because the publisher
names `release` (crates.io Trusted Publishing, below). The App can change
neither the environment nor the ruleset: both need admin. Name the
environment in the publisher only once the script reports it `ok`: a run
that names an environment GitHub does not have creates it open to every
branch.

To approve each publish by hand, add required reviewers to the
environment (**Settings > Environments > release**). The script keeps
reviewers and a wait timer set there.

### Immutable releases

The script turns on immutable releases. A published release then takes
no new assets and loses none, and its tag can't be moved or deleted, so
an archive someone downloaded and verified against its attestation stays
the one at that URL. `release.yml` is built for this: each build job
uploads its archive as a workflow artifact, and one `release` job, after
the crates.io publish, creates the release with all of them attached. If
you change `release.yml`, keep that shape. A workflow in which each build
job attaches its own archive breaks under the setting: the first job to
finish publishes the release, and every later upload is refused.

### Dependabot auto-merge

`dependabot-auto-merge.yml` enables auto-merge with a GitHub App's token.
A merge made with the default `GITHUB_TOKEN` starts no workflows, so
`main` would never get a push run for a Dependabot merge: nothing would
test the tree two sibling bumps leave behind, and push-only jobs would not
run. Until the App and its secrets exist, minting the token fails, so
every Dependabot PR shows a red **Enable auto-merge** check and waits for
you to merge it by hand. That check is not required, so the red is a
reminder, not a block. A Dependabot PR that edits
`dependabot-auto-merge.yml` itself shows a red **Hold a PR that edits this
workflow** check instead, and **Enable auto-merge** is skipped: a bump of
the token action would otherwise run with the App's key before review.
If an earlier push had already armed the PR, **Turn off auto-merge on a
held PR** turns auto-merge off, since GitHub keeps it on across pushes.
It does the same after a push you make to a Dependabot PR. Both checks are
required, so either one red blocks the merge: read the bump and merge it
by hand, ticking the box that bypasses the branch rules (open to an admin,
since the script leaves `enforce_admins` off). Without admin, a red
turn-off after your own push clears by re-running that job: the PR is no
longer armed, so it passes. `dependabot.yml` keeps that action out
of the weekly actions group, so its bump arrives as a PR of its own and
the rest of the week's action bumps still merge on their own.

The script turns on **Allow auto-merge** (with it off, the workflow's `gh
pr merge --auto` fails and nothing merges) and **Automatically delete
head branches**. It sets the App's Client ID and private key as
**Dependabot secrets**, not Actions secrets, because a Dependabot-triggered
run can read only Dependabot secrets.

The private key mints tokens for every repo the App is installed on, so
install it only where everyone with write access could be trusted with
all of them; a repo with outside collaborators gets its own App.

### Code security

The script turns on private vulnerability reporting, Dependabot alerts,
Dependabot security updates, CodeQL default setup, secret scanning, and
push protection. Issues stay on, since the advisory monitor files its
tracking issue there.

### crates.io Trusted Publishing

The release workflow publishes with a short-lived token minted from
GitHub's OIDC identity for this repo and this workflow. There is no
`CARGO_REGISTRY_TOKEN` secret to create, leak, or rotate.

- [ ] On crates.io, for your crate: **Settings > Trusted Publishing > Add a GitHub publisher** with owner `OWNER`, repository `REPO`, workflow `release.yml`, and environment `release` (Release environment, above).

  A crate that has never been published has no settings page yet. Publish
  the first version from your machine with a token scoped to
  `publish-new`, then add the trusted publisher and revoke the token; every
  later release goes through the workflow.

  If the publisher is missing or misnamed, the `Authenticate to crates.io`
  step fails and the run is red. That is the intended signal. The workflow
  has no "skip if not configured" path and no `continue-on-error` on the
  publish, because both turn a broken release into a green run with no
  crate.

- [ ] On the same page, tick **Require trusted publishing for all new
  versions**. The `release` environment and the tag ruleset limit only
  the tokens this workflow mints. Until the box is ticked, any crates.io
  API token with publish scope for the crate (one left on a laptop, in an
  old CI secret, or leaked) still publishes, and ticking it is what makes
  revoking the first-publish token stick. The cost: a hand `cargo
  publish` now needs the box unticked first, and ticked again after.

- [ ] Once the crate is on crates.io, tell cargo-vet it is this repo's own
  code. From the first publish on, `cargo vet` matches the path crate to
  the published version and fails every push ("non-crates.io-fetched
  packages match published crates.io versions") until the crate has a
  policy, and so does the vet gate on its release tag. Add to
  `supply-chain/config.toml`, once per published crate, and tag the
  commit that adds it, not the one you published from:

  ```toml
  [policy.<crate>]
  audit-as-crates-io = false
  ```

## Local setup

### Install tools

```bash
cargo install cargo-nextest cargo-deny cargo-mutants cargo-semver-checks prek
cargo install --locked cargo-vet@~0.10
```

cargo-vet stays on the minor that CI runs. CI installs cargo-vet through
`supply-chain.yml` in `padamson/rust-ci-workflows`, and cargo-vet refuses
an audit store written by a newer minor, so a local 0.11 would turn every
push and release tag red. Move the `~0.10` only after that workflow's
cargo-vet has moved and this repo's pin of it has followed.

The sibling-requirement hook (`scripts/check-sibling-reqs.sh`) also needs
`jq`, which macOS (15 and later) and the GitHub runners ship; elsewhere,
install it from your package manager.

If any `cargo install` fails with a rustc version mismatch (`requires rustc X.Y.Z or newer, while the currently active rustc version is ...`), run `rustup update stable` — or run `cargo install` from outside any directory containing a `rust-toolchain.toml` override. `cargo install` uses the *active* toolchain, which is directory-scoped when a toolchain file is present in the working tree.

### Enable pre-commit hooks

A committed `.pre-commit-config.yaml` does nothing until the hook is
installed, and skipping the install fails silently (your first commit
just goes in unhooked). Run these by hand once per clone, from your own
terminal: the install writes into `.git/hooks`, which the Claude Code
sandbox protects, so a session can't do it for you.

- [ ] Install the hook:

  ```bash
  prek install --overwrite
  ```

  `--overwrite` replaces any pre-existing `.git/hooks/pre-commit` from the
  legacy Python `pre-commit`. Without it, prek keeps the old hook at
  `.git/hooks/pre-commit.legacy` and runs both, so every check fires twice.
- [ ] Verify the hook is installed: `head -2 .git/hooks/pre-commit` shows
  `# File generated by prek` on its second line.
- [ ] Verify the hooks work, which also proves cargo-deny, nextest, and
  the rest are installed:

  ```bash
  prek run --all-files
  ```

### Verify everything works

```bash
cargo build
cargo nextest run
cargo deny --workspace check bans licenses sources
prek run cargo-lockpatrol --all-files
```

### Initialize cargo-vet

See the cargo-vet section below.

## cargo-vet initialization

Until `cargo vet init` has run, both the pre-commit `cargo vet` hook and
the CI `Supply Chain Review` job print a skip message and pass, so the
first commit and push of a new repo are not blocked on this section. A
release tag does not skip: its vet gate fails until `supply-chain/` is
committed, so nothing publishes unvetted.

After your first `cargo build`, initialize supply chain auditing:

```bash
cargo vet init
cargo vet import bytecode-alliance
cargo vet import embark-studios
cargo vet import fermyon
cargo vet import google
cargo vet import isrg
cargo vet import mozilla
cargo vet import zcash
```

`cargo vet import <name>` resolves the canonical URL for each known
trusted org — no need to pin a URL. Together, these seven imports
absorb the bulk of common transitive dependencies (in one dogfooding
run on a real project they converted 142 exemptions into real audits
without any maintainer work).

If your crate has no third-party dependencies yet, `cargo vet` passes immediately with nothing to audit. The imports above pre-seed trusted audit sets so that when you add your first dependency, the audits are already in place — you can safely defer the `cargo vet import ...` commands until then.

### Transitively trust publishers your imported orgs trust

The orgs you imported have already named individual publishers they
trust. `cargo vet trust` extends that trust to your tree, with no audit
work of your own. Which publishers you trust is your decision, so the
template ships no list. The steps below find the ones your imports
already agree on:

1. After the imports, run `cargo vet suggest`. Under a crate it
   recommends auditing, a `NOTE:` line names any publisher your imported
   orgs trust (*e.g.*, "isrg, mozilla, and bytecode-alliance trust
   rust-lang-owner").
2. Check that the trust is still current. The `NOTE:` counts every
   `[[trusted.*]]` entry an import has for the publisher, including ones
   whose `end` date has passed. Open the `audits.toml` at the `url` of
   the import's `[imports.<name>]` entry in `supply-chain/config.toml`
   and read the publisher's `end`. A lapsed entry is not a reason to
   trust; trusting that publisher anyway is your own call, and the commit
   that adds it should say why.
3. Trust each publisher whose entry is current, at `safe-to-deploy`:

   ```bash
   cargo vet trust --all <publisher> --criteria safe-to-deploy
   ```

   Without `--criteria` the command prompts, and it offers the level of
   the exemptions it replaces. That is `safe-to-run` while the tree holds
   only dev-dependencies, and `safe-to-run` trust stops covering a crate
   once it becomes a normal dependency.
4. A crate with more than one publisher is skipped, with a warning to
   rerun with `--allow-multiple-publishers` (and an error if nothing else
   was left to trust). Rerun with the flag. It lets `--all` trust the
   publisher for any crate they have published even one version of,
   which can be more than you meant, so read the `[[trusted.*]]` entries
   it added to `supply-chain/audits.toml` before you commit.
5. Run `cargo vet` and follow its prompts to exempt what is left.

On the template's own tree (as of November 2026) the trust step takes
`cargo vet` from 5 audited and 8 exempted to 10 and 3, and in one
dogfooding run on a real project it took 304 exemptions to 237.

A login stops covering a crate once its owner publishes through
crates.io Trusted Publishing. `cargo vet` then reports the publisher as
`github:<owner>/<repo>`, and the login's entry no longer matches the new
versions. Trust that identity for the crate instead:

```bash
cargo vet trust jiff github:BurntSushi/jiff --criteria safe-to-deploy
```

### Per-PR workflow for unvetted entries

**Never auto-regenerate exemptions in CI.** A Supply Chain Review
failure on a Dependabot PR is the *signal* that new unvetted code is
arriving — pause and decide before merging. Auto-regenerating
rubber-stamps every upstream change and defeats the point of
`cargo vet`.

The fix lands on `main`, not on the PR branch. Dependabot's rebase is a
force-push that drops any commit added to its branch, and a human push
turns the PR's auto-merge off, so it would need a hand merge anyway. For
each unvetted entry in a failing PR, on `main`:

- **`cargo vet certify <crate> <version>`** — gold standard. Read the
  diff (`diff -ru` of the two versions under `~/.cargo/registry/src/`),
  then attest.
- **An exemption for the new version** — bronze standard. Acceptable
  for patch bumps from known publishers; not for new transitives or
  majors. Add it by hand to `supply-chain/config.toml`, beside the old
  version's entry rather than in place of it, so `main` stays green
  until the PR merges. (`cargo vet regenerate exemptions` on `main`
  never sees the PR's version.)
- **Reject** if the diff looks sketchy.

Push, comment `@dependabot rebase` on the PR so its next run picks up
the audits, and run `cargo vet prune` once it merges.

## Agent skill

`skills/my-project/` is the shape of the skill this crate would ship:
the directory `npx skills add OWNER/REPO` installs into a consumer's
repo, so an agent there knows how to use the crate. As scaffolded it is
hidden from installers (`metadata.internal: true`) and nothing loads it.
Decide now:

- [ ] **Ship it.** Rename the directory to your crate name, remove the
  `internal` line from `SKILL.md`, write it for an agent that has never
  seen the crate, and fill `references/`. Every later content edit bumps
  `metadata.version`; the pre-commit hook and the `Skill version guard`
  CI job refuse one that doesn't. Keep the "Agent skill" block in
  `README.md`.

  Only if this repo uses its own crate (examples, an e2e suite, docs that
  exercise it) is it worth auto-loading the skill in-repo too. Claude
  Code discovers project skills at `.claude/skills/` alone, so add one
  tracked symlink and un-ignore it:

  ```bash
  ln -s ../../skills/<name> .claude/skills/<name>
  echo '!/.claude/skills/<name>' >> .gitignore
  ```

- [ ] **Don't ship one.** Delete `skills/`,
  `scripts/check-skill-version-bumped.sh`, the `skill-version-bumped`
  hook in `.pre-commit-config.yaml`, the `skill-version` job in
  `test.yml`, and the "Agent skill" block in `README.md`, then rerun
  `./scripts/github-settings.sh --apply` to drop `Skill version guard`
  from the required checks.

Skills of the tools this crate depends on are the other direction, and
CLAUDE.md covers them: `npx skills add <owner>/<repo>` once per clone,
content gitignored, pin tracked in `skills-lock.json`.

## Keeping `target/` under control

A project that builds many permutations (default, `--all-features`,
per-target, mutation testing, fuzzing) accumulates tens of gigabytes
under `target/`, most of it incremental-compilation cache with no
payoff outside a single edit-rebuild loop.

- **Sweep periodically.** `cargo-sweep` is unmaintained, so use a
  plain `find` (or `cargo-clean-all`, which is maintained). This lists
  every `target/` under `~/src` that Cargo made (its `CACHEDIR.TAG` says
  so) and in which nothing was modified in 30 days. A build that compiles
  anything counts as use, but a no-op build writes nothing, so a repo you
  only build or run, with no pull, lockfile change or toolchain update in
  that time, is listed too. Read the list, then add `&& rm -rf "$1"`
  inside the quotes:

  ```bash
  find ~/src -type d -name target -prune -exec sh -c \
    'grep -qs "created by cargo" "$1/CACHEDIR.TAG" && [ -z "$(find "$1" -mtime -30 -print -quit)" ] && echo "$1"' _ {} \;
  ```
- **Consider turning incremental off** once the permutation count grows:
  `[build] incremental = false` in `.cargo/config.toml`. CI already has
  it off (`Swatinem/rust-cache` sets `CARGO_INCREMENTAL=0`).
- **Build scripts that download large assets** (drivers, models,
  fixtures) must not write them into `OUT_DIR`: its path carries a
  per-toolchain, per-feature hash, so every permutation re-downloads and
  keeps its own copy. Write to a stable, version-keyed path outside
  `target/` (env-selectable, defaulting to `OUT_DIR` for zero-config
  local use), give the script a skip-download env var for compile-only
  jobs like MSRV, and cache that path in CI with its own `actions/cache`
  keyed on the asset version. `Swatinem/rust-cache` deliberately does not
  cache workspace crates' build-script output.

## Converting to a workspace

The template ships a single crate on purpose: one `Cargo.toml`, one
`src/lib.rs`, every CI invocation already carrying `--workspace` so
nothing needs to change when a second crate appears. Convert when a
second crate has a reason to exist (a `-core` library behind a CLI,
a proc-macro crate, a separate binary), not before.

1. `mkdir -p crates/<name>` and `git mv src tests crates/<name>/`.
2. Turn the root `Cargo.toml` into a virtual manifest:
   `[workspace] members = ["crates/*"]`, `resolver = "3"`, a
   `[workspace.package]` block holding `edition`, `rust-version`,
   `license`, `repository`, `authors`, and a `[workspace.dependencies]`
   table. Move the crate's own `[package]` to `crates/<name>/Cargo.toml`
   with `edition.workspace = true` and friends.
3. `.cargo/mutants.toml`: `examine_globs = ["crates/*/src/**/*.rs"]`.
   `deny.toml` already allows versionless path deps between private
   workspace members.
4. `release.yml` semver-checks and publishes every crate whose `publish`
   is not `false`, each at its own version, skipping a version already on
   crates.io. If one crate depends on another, replace the publish step's
   `cargo metadata` list with the crates in dependency order, since cargo
   resolves each from crates.io. Each published crate needs its own
   trusted-publisher entry, naming environment `release` like the first,
   and its own `audit-as-crates-io = false` policy. A `v*` tag releases
   every publishable crate whose version is not yet on crates.io; the
   tag's version has to match at least one of them, and it names the
   archives and picks the CHANGELOG section for the release notes. Every
   publishable crate, including one the tag does not release, must
   require its workspace siblings at their full current versions
   (`version = "0.4.1"`, not `"0.4"`). `scripts/check-sibling-reqs.sh`
   checks that from a pre-commit hook and the `Lint` job, so the commit
   that bumps a crate and leaves a dependent's line alone fails, and
   again on the tag, where a stale line fails the release before it
   builds. A crate new to the workspace is published by hand once,
   like the first, before its trusted publisher can exist.
5. Run `cargo nextest run --workspace`, `cargo clippy --all-targets
   --all-features -- -D warnings`, `cargo deny --workspace check bans
   licenses sources`, `prek run cargo-lockpatrol --all-files`, and
   `./scripts/mutants.sh --working --list` before committing; the last
   one confirms the mutants config still resolves files.

## Reporting the build commit from `--version`

For a binary people install from source (`cargo install --git`, or
`--path`), make `--version` name the build. The bare crate version means
the release: a clean checkout at the release tag, or a packaged copy,
which is taken to be the published one whatever commit it was packaged
from. Every other build names its commit:

| Built from | `--version` prints |
|---|---|
| A packaged copy (crates.io, an unpacked `.crate`), when cargo packaged it from a git checkout, as the release job does | `0.1.0` |
| A clean checkout at the commit tagged `v0.1.0`, or `cargo install --git <url> --tag v0.1.0` | `0.1.0` |
| A clean checkout at any other commit | `0.1.0 (abc1234)` |
| A checkout whose sources differ from HEAD, untracked files included | `0.1.0 (abc1234-dirty)` |
| A tree with no `.git` (a ZIP download, a vendored git dependency), or a checkout git cannot read | `0.1.0 (commit unknown)` |

The decisions live in `build/build_id.rs`, which `build.rs` and the
tests both include, so they are unit-tested without git; `build.rs` only
reads git. Add `build/build_id.rs`:

```rust
//! Shared by `build.rs` and `tests/version.rs`, so its decisions are
//! tested without running git.

/// What the binary is built from, relative to the crate's directory, and
/// the ignore rules that say which untracked files count. An edit under
/// any of them, or a file git neither ignores nor tracks, marks the build
/// `-dirty`. Each is watched, so the mark comes with the edit or the new
/// file and goes with its revert or commit.
pub const SOURCES: &[&str] = &[
    "Cargo.toml",
    "Cargo.lock",
    "build.rs",
    "build",
    "src",
    ".gitignore",
];

/// Where the build's source came from, as far as git can tell.
pub enum Source<'a> {
    /// A packaged copy (crates.io, `cargo vendor` of a registry crate),
    /// which the release job publishes from its tag.
    Packaged,
    /// No commit to name: a source tree without git (a ZIP download, a
    /// vendored git dependency), or a checkout git could not read.
    Unknown,
    /// HEAD, by its short `sha`; `dirty` when [`SOURCES`] differ from it,
    /// and the full names of the `refs` that point at it.
    Commit {
        sha: &'a str,
        dirty: bool,
        refs: &'a [&'a str],
    },
}

/// The version `--version` prints. Bare only for the release: a packaged
/// copy, or a clean tree at a commit tagged `v<version>`. Anything else
/// names its commit, or says it is unknown.
pub fn build_id(version: &str, source: &Source) -> String {
    match source {
        Source::Packaged => version.to_string(),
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

/// `refs/tags/v<version>`, or that tag under a remote's namespace, where
/// cargo keeps the tag a git dependency was asked for
/// (`refs/remotes/origin/tags/v<version>`). cargo gives a branch named
/// `tags/v<version>` the same name, so the repository must have none.
fn is_release_tag(name: &str, version: &str) -> bool {
    let tag = format!("tags/v{version}");
    name.strip_prefix("refs/").is_some_and(|name| {
        name == tag
            || name
                .strip_prefix("remotes/")
                .and_then(|name| name.split_once('/'))
                .is_some_and(|(_, name)| name == tag)
    })
}

/// The names of the refs that a `git ls-remote` `listing` shows pointing at
/// `head`, a full object id. An annotated tag points at it through the
/// `^{}` line that peels it.
pub fn refs_at<'a>(listing: &'a str, head: &str) -> Vec<&'a str> {
    listing
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .filter(|(id, _)| *id == head)
        .map(|(_, name)| name.strip_suffix("^{}").unwrap_or(name))
        .collect()
}

/// The `git rev-parse` arguments whose answer [`ref_watches`] reads, in
/// the order it reads them: the common directory, then each path HEAD,
/// the refs, and the release tag `v<version>` live at, and the branch's
/// ref file unless HEAD is detached (`branch` empty). `--git-path`
/// resolves each in a worktree too, relative to the directory git runs in.
/// `reftable` there is the worktree's own stack; branches and tags go to
/// the common directory's, hence `--git-common-dir`.
pub fn ref_query(version: &str, branch: &str) -> Vec<String> {
    let mut query = vec!["rev-parse".to_string(), "--git-common-dir".to_string()];
    let release_tag = format!("refs/tags/v{version}");
    let paths = [
        "HEAD",
        "packed-refs",
        "reftable",
        "refs/heads",
        "refs/tags",
        release_tag.as_str(),
    ];
    for path in paths
        .into_iter()
        .chain((!branch.is_empty()).then_some(branch))
    {
        query.extend(["--git-path".to_string(), path.to_string()]);
    }
    query
}

/// The paths to re-run on, from git's answer to [`ref_query`]. `None`
/// when the answer is short, which means git did not run.
///
/// The release tag and the branch are each watched as their own loose ref
/// file while it exists, and as the directory it will be written under
/// while it does not (the tag is not made yet, or the ref is packed). Paths
/// that do not exist are dropped, since cargo re-runs on every build for
/// one.
pub fn ref_watches(resolved: &[&str], exists: impl Fn(&str) -> bool) -> Option<Vec<String>> {
    let [
        common,
        head,
        packed,
        reftable,
        heads_dir,
        tags_dir,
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
```

`build/git_location.rs`, so git reads this checkout even when cargo runs
from a git hook in another repository, which exports `GIT_DIR`:

```rust
//! Running git in the repository the caller chose. Shared by `build.rs`
//! and `tests/version.rs`, which include this file by path, so both clear
//! the same variables.

use std::process::Command;

/// The variables that tie git to one repository: the ones `git rev-parse
/// --local-env-vars` lists (and `GIT_INTERNAL_SUPER_PREFIX`, which git
/// before 2.40 listed), less `GIT_CONFIG_COUNT` and
/// `GIT_CONFIG_PARAMETERS`. Those two carry configuration, a credential or
/// a proxy among it, and git keeps them itself when it runs in a submodule.
pub(crate) const GIT_LOCATION_VARS: &[&str] = &[
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_COMMON_DIR",
    "GIT_CONFIG",
    "GIT_DIR",
    "GIT_GRAFT_FILE",
    "GIT_IMPLICIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_INTERNAL_SUPER_PREFIX",
    "GIT_NO_REPLACE_OBJECTS",
    "GIT_OBJECT_DIRECTORY",
    "GIT_PREFIX",
    "GIT_REPLACE_REF_BASE",
    "GIT_SHALLOW_FILE",
    "GIT_WORK_TREE",
];

/// Remove [`GIT_LOCATION_VARS`] from `command`'s environment, so git finds
/// its repository from the directory it runs in. A git hook exports
/// `GIT_DIR` (in a linked worktree, without `GIT_WORK_TREE`), and every
/// process started from the hook inherits it.
pub(crate) fn clear_git_location(command: &mut Command) {
    for var in GIT_LOCATION_VARS {
        command.env_remove(var);
    }
}
```

and `build.rs`:

```rust
//! Makes `--version` name the build: the bare version for the release,
//! and the commit, marked `-dirty` for uncommitted edits, for anything
//! else. `build_id` decides the string; this reads git for it.

#[path = "build/build_id.rs"]
mod build_id;
#[path = "build/git_location.rs"]
mod git_location;

use build_id::Source;
use std::path::Path;
use std::process::{Command, Stdio};

fn main() {
    let version = env!("CARGO_PKG_VERSION");

    // A packaged copy (crates.io, an unpacked tarball) carries cargo's
    // `.cargo_vcs_info.json`. Other than that, only this crate's own
    // checkout (`.git` is a file in a worktree): git run from anywhere else
    // would walk up to whatever repository is around it, a home directory
    // under git or a project that vendors it, and report that one's HEAD.
    if Path::new(".cargo_vcs_info.json").exists() {
        watch_build_script();
        emit_version(version, &Source::Packaged);
        return;
    }
    if !Path::new(".git").exists() {
        watch_build_script();
        emit_version(version, &Source::Unknown);
        return;
    }

    // Ahead of everything that can fail: a build that could not read git
    // has to run again once it can, to name its commit.
    watch_refs(version);
    for source in build_id::SOURCES
        .iter()
        .filter(|path| Path::new(path).exists())
    {
        println!("cargo:rerun-if-changed={source}");
    }

    let (Some(head), Some(sha)) = (
        git(&["rev-parse", "HEAD"]),
        git(&["rev-parse", "--short", "HEAD"]),
    ) else {
        println!(
            "cargo:warning=git could not read HEAD in this checkout; --version says the commit is unknown"
        );
        emit_version(version, &Source::Unknown);
        return;
    };

    // `--no-optional-locks`: a build must not take the index lock from a
    // git command the user is running. Untracked files count, so staging a
    // new one, which changes no watched path, does not change the answer.
    let mut status = vec![
        "--no-optional-locks",
        "status",
        "--porcelain",
        "--untracked-files=normal",
        "--",
    ];
    status.extend(build_id::SOURCES);
    let dirty = match git(&status) {
        Some(changes) => !changes.is_empty(),
        // Not knowing is not clean: a clean mark could pass for the release.
        None => {
            println!(
                "cargo:warning=git could not compare the sources with HEAD; --version marks the build -dirty"
            );
            true
        }
    };

    // `for-each-ref`, not `git tag`: with `column.ui=always`, `git tag`
    // prints several tags to a line even into a pipe.
    //
    // A failed query is not "no tags": on the release commit it would print
    // a sha. Keep the sha, which cannot pass for a release, and say so.
    let tags = git(&[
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
    let origin = local_origin_refs();
    let refs: Vec<&str> = tags
        .lines()
        .chain(build_id::refs_at(&origin, &head))
        .collect();
    emit_version(
        version,
        &Source::Commit {
            sha: &sha,
            dirty,
            refs: &refs,
        },
    );
}

fn emit_version(version: &str, source: &Source) {
    println!(
        "cargo:rustc-env=CRATE_VERSION_WITH_BUILD={}",
        build_id::build_id(version, source)
    );
}

/// With no `rerun-if-changed` at all, cargo re-runs the script whenever
/// any file in the package changes.
fn watch_build_script() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=build");
}

/// The refs of `origin`, as `git ls-remote` lists them, in cargo's
/// checkout of a git dependency (marked by `.cargo-ok`). cargo clones it
/// from its own copy on this machine, which holds the tag it was asked for;
/// the checkout does not. Empty anywhere else, where `origin` may be a
/// network call away.
fn local_origin_refs() -> String {
    if !Path::new(".cargo-ok").exists() {
        return String::new();
    }
    git(&["remote", "get-url", "origin"])
        .and_then(|url| git(&["ls-remote", &url]))
        .unwrap_or_default()
}

/// Re-run when the answer can have changed: a checkout (HEAD), a commit on
/// the checked-out branch, the release tag arriving or going, and a repack
/// (`packed-refs`, or `reftable` in a repo that uses that format). Which
/// paths stand for those is `build_id::ref_watches`'s decision.
fn watch_refs(version: &str) {
    // Empty on a detached HEAD, where a commit rewrites HEAD itself.
    let branch = git(&["symbolic-ref", "-q", "HEAD"]).unwrap_or_default();
    let query = build_id::ref_query(version, &branch);
    let query: Vec<&str> = query.iter().map(String::as_str).collect();
    let resolved = git(&query).unwrap_or_default();
    let resolved: Vec<&str> = resolved.lines().collect();
    match build_id::ref_watches(&resolved, |path| Path::new(path).exists()) {
        Some(paths) => {
            for path in paths {
                println!("cargo:rerun-if-changed={path}");
            }
        }
        // git cannot run here at all (not on PATH, or it refuses the
        // checkout), so the build says the commit is unknown, which cannot
        // pass for the release. Watching PATH and HEAD tries again when git
        // may have appeared and at the next checkout, without recompiling
        // the crate on every build.
        None => {
            let head = if Path::new(".git/HEAD").exists() {
                ".git/HEAD"
            } else {
                ".git"
            };
            println!("cargo:rerun-if-changed={head}");
            println!("cargo:rerun-if-env-changed=PATH");
        }
    }
}

/// Trimmed stdout of a git command that succeeded, empty when it printed
/// nothing; `None` when it failed.
fn git(args: &[&str]) -> Option<String> {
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
```

With clap derive: `#[command(version = env!("CRATE_VERSION_WITH_BUILD"))]`.
A second binary in the crate needs the same line, or it prints clap's
bare version; the test below that compares `--version` with git can
compare the two binaries too.

The `-dirty` mark has a cost: any edit under `SOURCES` re-runs `build.rs`,
and cargo then recompiles every target in the package even when the id did not
change, so an edit to the binary alone rebuilds the library too.

`SOURCES` has to list every input to the build, so add any the crate
has outside it: `.cargo/config.toml`, `rust-toolchain.toml`, a file that
`include_str!` reads from outside `src`. With an input left out, a build
at the release tag with that file edited prints the bare version.

The id describes the tree as `build.rs` last saw it, and `build.rs`
re-runs only when a watched path changes. Four changes move none of
them:

- A file's mode (`chmod +x src/main.rs`).
- `git rm --cached` of a source.
- An ignore rule outside `.gitignore` (`.git/info/exclude`, or the file
  `core.excludesFile` names).
- `git init` and a first commit in a tree that was built with no `.git`,
  or git starting to work in a checkout it refused (a `safe.directory`
  entry). Watching a `.git` that does not exist would re-run the script
  on every build.

After one of them the id keeps its last answer, and the last test below
fails, until the next edit or commit. `touch build.rs` clears it sooner.
A stale id from the first three describes the binary correctly, since
none of them changes what was compiled, and a stale `(commit unknown)`
cannot pass for the release.

In a workspace member under `crates/<name>/`, the repository root is two
levels up: check `../../.git` and `../../.cargo-ok`, watch `../../.git/HEAD`
in the fallback, and list in `SOURCES` the workspace's `Cargo.toml`,
`Cargo.lock`, and `.gitignore`, and the `src` and `Cargo.toml` of every
member the binary is built from. `.cargo_vcs_info.json` stays in the crate's own directory.
In `tests/version.rs`, look for `manifest_dir.join("../../.git")` too.

`cargo install --git <url> --tag v<version>` builds a checkout with no
tags, so `build.rs` asks cargo's own copy of the repository, the
checkout's `origin` on local disk, which holds the tag as
`refs/remotes/origin/tags/v<version>`. cargo names a branch called
`tags/v<version>` the same way, so never create one. cargo's copy holds
the tag once a `--tag` or `--rev` install has fetched it. An install from
a branch (the default included) whose head is the release commit names
the sha on a fresh `CARGO_HOME`, and prints the bare version only where
an earlier install fetched the tag.

Test the decisions, and the built binary against git, in
`tests/version.rs`. The last test asks git directly rather than through
`build.rs`, so a build script that stops consulting git, or misreads it,
fails:

```rust
//! What `--version` prints: the decision `build.rs` makes from what git
//! reports, unit-tested without git, and the built binary checked against
//! git itself.

#[path = "../build/build_id.rs"]
mod build_id;
#[path = "../build/git_location.rs"]
mod git_location;

use build_id::{Source, build_id, ref_query, ref_watches, refs_at};
use std::path::Path;
use std::process::Command;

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
fn a_packaged_copy_prints_the_bare_version() {
    assert_eq!(build_id("0.1.0", &Source::Packaged), "0.1.0");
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

// `cargo install --git <url> --tag v0.1.0` builds a checkout with no tags;
// cargo's own copy of the repository holds the tag, under this name.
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
fn the_refs_at_head_include_an_annotated_tag_through_its_peeled_line() {
    let head = "1111111111111111111111111111111111111111";
    let listing = format!(
        "{head}\tHEAD\n\
         2222222222222222222222222222222222222222\trefs/remotes/origin/tags/v0.1.0\n\
         {head}\trefs/remotes/origin/tags/v0.1.0^{{}}\n\
         {head}\trefs/tags/light\n\
         3333333333333333333333333333333333333333\trefs/tags/v0.0.9"
    );
    assert_eq!(
        refs_at(&listing, head),
        ["HEAD", "refs/remotes/origin/tags/v0.1.0", "refs/tags/light"]
    );
}

#[test]
fn the_ref_query_asks_for_the_release_tag_and_the_branch() {
    assert_eq!(
        ref_query("0.1.0", "refs/heads/main"),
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
            "refs/tags/v0.1.0",
            "--git-path",
            "refs/heads/main",
        ]
    );
}

#[test]
fn a_detached_head_asks_for_no_branch() {
    let query = ref_query("0.1.0", "");
    assert_eq!(query.last().map(String::as_str), Some("refs/tags/v0.1.0"));
}

/// git's answer to [`ref_query`] for a repository at `.git`, with HEAD on
/// `main` unless `detached`.
fn resolved(detached: bool) -> Vec<&'static str> {
    let mut lines = vec![
        ".git",
        ".git/HEAD",
        ".git/packed-refs",
        ".git/reftable",
        ".git/refs/heads",
        ".git/refs/tags",
        ".git/refs/tags/v0.1.0",
    ];
    if !detached {
        lines.push(".git/refs/heads/main");
    }
    lines
}

fn watches(resolved: &[&str], existing: &[&str]) -> Vec<String> {
    ref_watches(resolved, |path| existing.contains(&path)).expect("a full answer")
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

// Before the release tag is made, and once `git gc` packs the branch, the
// file that changes has no path yet: its directory is what gets written.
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
    answer[0] = ".git-common";
    answer[3] = ".git/worktrees/wt/reftable";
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

#[test]
fn a_short_answer_means_git_did_not_run() {
    assert_eq!(ref_watches(&[], |_| true), None);
    assert_eq!(ref_watches(&resolved(true)[..6], |_| true), None);
}

/// `--version` has to tell a build from `main` from the last release, or
/// "rebuild from `main` to get the fix" is advice a consumer can't verify.
/// git is the oracle, asked here and not through `build.rs`.
#[test]
fn version_is_bare_exactly_when_the_tree_is_the_clean_release() {
    let text = version_of(env!("CARGO_BIN_EXE_my-project"));
    let bare = concat!("my-project ", env!("CARGO_PKG_VERSION"));
    let id = text
        .strip_prefix(bare)
        .unwrap_or_else(|| panic!("`{text}` must start with `{bare}`"));

    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    if manifest_dir.join(".cargo_vcs_info.json").exists() {
        assert_eq!(id, "", "a packaged copy reports the bare version");
        return;
    }
    let head = manifest_dir
        .join(".git")
        .exists()
        .then(|| git_stdout(&["rev-parse", "HEAD"]))
        .flatten();
    let Some(head) = head else {
        assert_eq!(id, " (commit unknown)", "no commit to name here");
        return;
    };
    let mut status = vec!["status", "--porcelain", "--untracked-files=normal", "--"];
    status.extend(build_id::SOURCES);
    let dirty = git_stdout(&status).is_none_or(|changes| !changes.is_empty());
    // `--no-column`: with `column.ui=always`, git puts several tags on a
    // line even into a pipe.
    let on_release_tag =
        git_stdout(&["tag", "--no-column", "--points-at", "HEAD"]).is_some_and(|tags| {
            tags.lines()
                .any(|tag| tag == concat!("v", env!("CARGO_PKG_VERSION")))
        });
    if on_release_tag && !dirty {
        assert_eq!(id, "", "the clean release reports the bare version");
        return;
    }

    let sha = id
        .strip_prefix(" (")
        .and_then(|id| id.strip_suffix(')'))
        .and_then(|id| {
            if dirty {
                id.strip_suffix("-dirty")
            } else {
                Some(id)
            }
        })
        .unwrap_or_else(|| {
            panic!("a build that is not the clean release names its commit, -dirty={dirty}; got `{text}`")
        });
    // By prefix against the full sha: the length git abbreviates to grows
    // with the object count, so the short sha asked for now can be longer
    // than the one baked in at build time. Four is the shortest
    // `core.abbrev` allows.
    assert!(
        sha.len() >= 4 && head.starts_with(sha),
        "`{sha}` must abbreviate HEAD, {head}"
    );
}

/// The trimmed `--version` line of the binary at `path`.
fn version_of(path: &str) -> String {
    let out = Command::new(path)
        .arg("--version")
        .output()
        .unwrap_or_else(|e| panic!("run {path}: {e}"));
    assert!(
        out.status.success(),
        "{path} --version failed; stderr:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// Trimmed stdout of git run in this crate's directory, `None` when it
/// fails. Only the variables that name a repository are cleared, as
/// `build.rs` clears them, so the two read git with the same
/// configuration.
fn git_stdout(args: &[&str]) -> Option<String> {
    let mut git = Command::new("git");
    git_location::clear_git_location(&mut git);
    let out = git
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(args)
        .output()
        .ok()
        .filter(|out| out.status.success())?;
    Some(String::from_utf8(out.stdout).ok()?.trim().to_string())
}
```

The tests run on a debug build in a checkout; the binaries the release
ships come from each runner's own git. Check them in `release.yml`,
after "Build release binary", on every leg (the x86_64 macOS binary runs
on its arm64 runner through Rosetta, as the leg's tests already do). It
expects `--version` to print `<binary> <version>`, which clap does when
the command's name is the binary's:

```yaml
      - name: Check the release binary reports the bare version
        if: env.BINARY != ''
        shell: bash
        run: |
          ext=""
          if [ "$RUNNER_OS" = Windows ]; then ext=.exe; fi
          got=$("target/${{ matrix.target }}/release/$BINARY$ext" --version)
          want="$BINARY ${GITHUB_REF_NAME#v}"
          if [ "$got" != "$want" ]; then
            echo "::error::--version printed '$got', expected '$want'"
            exit 1
          fi
```

`examine_globs` in `.cargo/mutants.toml` covers `src/` only, so no
mutation run reaches `build/`. Mutate `build_id.rs` by hand and confirm
a test fails each time: drop the `-dirty` arm, match the release tag by
prefix, drop the remote-namespace match, keep the `^{}` suffix in
`refs_at`, and watch the directory even when the loose ref file exists.

## Release ceremony (final step — cut vX.Y.Z)

Only run this after every box above is checked and your first feature PR has merged.

1. Promote `## [Unreleased]` in `CHANGELOG.md` to `## [X.Y.Z] - YYYY-MM-DD` (use today's date); leave a fresh `## [Unreleased]` above it for future work.
2. Update the compare links at the bottom of `CHANGELOG.md`:
   - Change `[Unreleased]` to `https://github.com/OWNER/REPO/compare/vX.Y.Z...HEAD`.
   - Add `[X.Y.Z]: https://github.com/OWNER/REPO/releases/tag/vX.Y.Z`.
3. Update the version in `Cargo.toml` to `X.Y.Z`.
4. Remove this file and the settings script, which you won't need again,
   and the "GitHub settings" bullet under `## Manual checks` in
   `CLAUDE.md`, which runs the script:
   `git rm SETUP.md scripts/github-settings.sh`. Then check that nothing
   left in the tree points at either one. This prints nothing when
   nothing does; fix any line it finds (an edit under `skills/` also
   bumps that skill's `metadata.version`):
   ```bash
   git grep -n -e SETUP -e github-settings -- ':!CHANGELOG.md'
   ```
5. Commit, tag, push:
   ```bash
   git add -u
   git commit -m "Release vX.Y.Z"
   git tag vX.Y.Z
   git push origin main --tags
   ```
6. Watch the Release workflow. On success, verify end-to-end:
   ```bash
   cargo install <crate> && <crate> --version
   ```
