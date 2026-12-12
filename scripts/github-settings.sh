#!/usr/bin/env bash
# The check and fix functions are called through run_item's arguments.
# shellcheck disable=SC2329
# Check, and with --apply set, the GitHub settings SETUP.md lists for this
# repo: the ones no file in the tree can carry. Run from anywhere in the
# checkout; the repo is the one `gh repo view` names.
#
#   ./scripts/github-settings.sh              # report, change nothing
#   ./scripts/github-settings.sh --apply      # set whatever is off
#   ./scripts/github-settings.sh --apply \
#       --app-client-id <id> --app-key <app>.private-key.pem
#                                             # also write the merge App's secrets
#
# One line per setting: `ok`, `set` (changed by this run), `DRIFT` (off,
# and --check or no input to fix it), `FAILED` (--apply tried and it did
# not take), `UNREAD` (gh could not read it), or `manual` (no API this
# script can use; do it on github.com). Exit 0 when nothing is DRIFT,
# FAILED or UNREAD, 1 otherwise, 2 on a usage error.
#
# Run it from a plain terminal. In a Claude Code session every `gh` call
# inside it runs sandboxed and fails, and that is deliberate: these are
# admin changes, so a session does not get to make them. Setup, not a
# standing tool: rerun it after a change to the required checks (the seed
# skill deleted, a workspace conversion), and delete it with SETUP.md in
# the release ceremony. Deleting dependabot-auto-merge.yml is one too, and
# the rerun comes first, from that branch: the PR that deletes it never
# runs the two checks that workflow adds to the list.
set -euo pipefail

usage() {
  awk 'NR > 3 { if (!/^#/) exit; sub(/^# ?/, ""); print }' "$0"
  exit "${1:-2}"
}

mode=check
app_client_id=""
app_key=""
while [ $# -gt 0 ]; do
  case $1 in
    --check) mode=check ;;
    --apply) mode=apply ;;
    --app-client-id) [ $# -ge 2 ] || usage; app_client_id=$2; shift ;;
    --app-key) [ $# -ge 2 ] || usage; app_key=$2; shift ;;
    -h | --help) usage 0 ;;
    *) echo "unknown argument: $1" >&2; usage ;;
  esac
  shift
done
if [ "${app_client_id:+x}" != "${app_key:+x}" ]; then
  echo "--app-client-id and --app-key go together" >&2
  exit 2
fi
if [ -n "$app_key" ]; then
  if [ ! -r "$app_key" ]; then echo "cannot read $app_key" >&2; exit 2; fi
  if [ "$mode" != apply ]; then
    echo "--app-client-id and --app-key set secrets, so they need --apply" >&2
    exit 2
  fi
  # Absolute before the cd below, so a path relative to the caller still reads.
  app_key="$(cd "$(dirname "$app_key")" && pwd)/$(basename "$app_key")"
fi

cd "$(git rev-parse --show-toplevel)"
if ! repo=$(gh repo view --json nameWithOwner --jq .nameWithOwner 2>&1); then
  echo "gh cannot read this repo: $repo" >&2
  exit 1
fi

# The jobs a PR runs that gate a merge. Semver preview, the full mutation
# run and the auto-merge job stay off on purpose (SETUP.md, "Branch
# protection").
required_checks() {
  main_checks
  auto_merge_checks
}

# Required checks that also run on main. Skill version guard exists only
# while skills/ does.
main_checks() {
  printf '%s\n' \
    "MSRV Check" \
    "Lint" \
    "Test on ubuntu-latest" \
    "Test on macos-latest" \
    "Test on windows-latest" \
    "supply-chain / License & Dependency Check" \
    "supply-chain / Supply Chain Review" \
    "mutation / Mutation Testing (diff)"
  if [ -d skills ]; then echo "Skill version guard"; fi
}

# The auto-merge workflow's hold and turn-off, which run only on pull
# requests (SETUP.md, "Branch protection"). Required only while the
# workflow exists, or every PR would wait on them.
auto_merge_wf=.github/workflows/dependabot-auto-merge.yml
auto_merge_checks() {
  if [ -f "$auto_merge_wf" ]; then
    printf '%s\n' \
      "Hold a PR that edits this workflow" \
      "Turn off auto-merge on a held PR"
  fi
}

# Every tag pattern release.yml triggers on, for the ruleset and the release
# environment. Blank and comment lines inside the list are skipped and a
# trailing comment is cut, since a pattern missed here is a tag the ruleset
# leaves open. A shape this does not read (a flow list, other indentation)
# yields no patterns, which read_tag_patterns reports as unreadable.
tag_patterns() {
  awk '
    /^on:/ { on = 1; next }
    on && /^[^ #]/ { exit }
    on && /^    tags:/ { tags = 1; next }
    tags && /^[[:space:]]*(#|$)/ { next }
    tags && /^      - / {
      sub(/^      - /, ""); sub(/[[:space:]]+#.*$/, ""); gsub(/["'"'"']/, "")
      sub(/[[:space:]]+$/, ""); print; next
    }
    tags { exit }
  ' .github/workflows/release.yml
}

# Sets $patterns (declare it local), or returns 2 with $detail set. `+`, `?`
# and a leading `!` mean something else to a workflow than to GitHub's
# fnmatch, so a pattern with them is left to set by hand.
read_tag_patterns() {
  local odd
  patterns=$(tag_patterns)
  if [ -z "$patterns" ]; then
    detail="no tag patterns found under on.push.tags in release.yml"; return 2
  fi
  odd=$(printf '%s\n' "$patterns" | grep -E '[+?]|^!' | paste -sd, -) || :
  if [ -n "$odd" ]; then
    detail="release.yml tag patterns GitHub would match differently here: $odd; set this by hand"
    return 2
  fi
}

status=0
detail=""

report() { printf '%-8s%s\n' "$1" "$2"; }
fail() { report "$1" "$2"; status=1; }

# run_item <label> <check> <fix> [async|force]
# A check returns 0 when the setting is right, 1 when it is off, 2 when it
# could not be read, and leaves a reason in $detail. A fix returns 0 when
# GitHub took the change, 3 when it needs input this run was not given; an
# empty fix means there is nothing to set, so the item reports as a plain run
# does. `async` trusts the fix's response instead of re-reading, for a
# setting GitHub applies in the background. `force` runs the fix under
# --apply even when the check passes.
# A check or fix runs on the left of `||`, so errexit is off inside it.
run_item() {
  local label=$1 check=$2 fix=$3 opt=${4:-} rc=0
  detail=""
  $check || rc=$?
  case $rc in
    0) if [ "$mode" != apply ] || [ "$opt" != force ]; then report ok "$label"; return; fi ;;
    2) fail UNREAD "$label: $detail"; return ;;
  esac
  if [ "$mode" != apply ] || [ -z "$fix" ]; then
    fail DRIFT "$label${detail:+: $detail}"; return
  fi
  detail=""; rc=0
  $fix || rc=$?
  case $rc in
    0) ;;
    3) fail DRIFT "$label: $detail"; return ;;
    *) fail FAILED "$label: $detail"; return ;;
  esac
  if [ "$opt" = async ]; then
    report set "$label (GitHub applies it in the background; --check confirms)"
    return
  fi
  detail=""; rc=0
  $check || rc=$?
  if [ $rc -eq 0 ]; then
    report set "$label"
  else
    fail FAILED "$label: still off after the change${detail:+ ($detail)}"
  fi
}

# Run a mutating gh call; on failure its stderr becomes $detail. Stdin
# (a heredoc or a file redirected onto the call) reaches gh.
gh_set() { detail=$(gh "$@" 2>&1 >/dev/null); }

# missing_from <have>: the names on stdin not in <have>, comma-joined.
missing_from() {
  local have=$1 name missing=""
  while IFS= read -r name; do
    printf '%s\n' "$have" | grep -qxF "$name" || missing="$missing${missing:+, }$name"
  done
  printf '%s' "$missing"
}

# --- Issues (the advisory monitor files its tracking issue) ---------------
check_issues() {
  local out
  out=$(gh api "repos/$repo" --jq .has_issues 2>&1) || { detail=$out; return 2; }
  [ "$out" = true ] && return 0
  detail="Issues are off"; return 1
}
fix_issues() { gh_set api -X PATCH "repos/$repo" -F has_issues=true; }

# --- Pull requests: auto-merge and head-branch deletion -------------------
check_pr_settings() {
  local out
  out=$(gh api "repos/$repo" --jq '"\(.allow_auto_merge) \(.delete_branch_on_merge)"' 2>&1) || { detail=$out; return 2; }
  [ "$out" = "true true" ] && return 0
  detail="allow_auto_merge and delete_branch_on_merge are $out"; return 1
}
fix_pr_settings() {
  gh_set api -X PATCH "repos/$repo" -F allow_auto_merge=true -F delete_branch_on_merge=true
}

# --- Secret scanning and push protection -----------------------------------
check_secret_scanning() {
  local out
  out=$(gh api "repos/$repo" --jq '"\(.security_and_analysis.secret_scanning.status) \(.security_and_analysis.secret_scanning_push_protection.status)"' 2>&1) || { detail=$out; return 2; }
  [ "$out" = "enabled enabled" ] && return 0
  if [ "$out" = "null null" ]; then
    detail="security_and_analysis is not readable (needs admin on the repo)"; return 2
  fi
  detail="secret scanning and push protection are $out"; return 1
}
fix_secret_scanning() {
  gh_set api -X PATCH "repos/$repo" --input - <<'JSON'
{"security_and_analysis": {"secret_scanning": {"status": "enabled"}, "secret_scanning_push_protection": {"status": "enabled"}}}
JSON
}

# --- Private vulnerability reporting ---------------------------------------
check_private_reporting() {
  local out
  out=$(gh api "repos/$repo/private-vulnerability-reporting" --jq .enabled 2>&1) || { detail=$out; return 2; }
  [ "$out" = true ] && return 0
  detail="off"; return 1
}
fix_private_reporting() { gh_set api -X PUT "repos/$repo/private-vulnerability-reporting"; }

# --- Dependabot alerts (204 on, 404 "disabled" off) ------------------------
check_alerts() {
  local out
  if out=$(gh api "repos/$repo/vulnerability-alerts" 2>&1); then return 0; fi
  case $out in
    *"Vulnerability alerts are disabled"*) detail="off"; return 1 ;;
    *) detail=$out; return 2 ;;
  esac
}
fix_alerts() { gh_set api -X PUT "repos/$repo/vulnerability-alerts"; }

# --- Dependabot security updates (needs alerts on first) -------------------
# With alerts off this read may fail; that is off, not unreadable.
check_security_updates() {
  local out rc=0
  if ! out=$(gh api "repos/$repo/automated-security-fixes" --jq .enabled 2>&1); then
    check_alerts || rc=$?
    if [ "$rc" -eq 1 ]; then detail="off (Dependabot alerts are off)"; return 1; fi
    detail=$out; return 2
  fi
  [ "$out" = true ] && return 0
  detail="off"; return 1
}
fix_security_updates() { gh_set api -X PUT "repos/$repo/automated-security-fixes"; }

# --- Code scanning: CodeQL default setup ------------------------------------
check_codeql() {
  local out
  out=$(gh api "repos/$repo/code-scanning/default-setup" --jq .state 2>&1) || { detail=$out; return 2; }
  [ "$out" = configured ] && return 0
  detail="default setup is $out"; return 1
}
fix_codeql() { gh_set api -X PATCH "repos/$repo/code-scanning/default-setup" -f state=configured; }

# --- Release-tag ruleset -----------------------------------------------------
ruleset_name="release tags"
# This repo's own rulesets only: an inherited org ruleset of the same name
# cannot be updated here. The first of any duplicates is the one checked.
ruleset_id() {
  gh api "repos/$repo/rulesets?includes_parents=false" \
    --jq "[.[] | select(.name == \"$ruleset_name\") | .id] | first // empty"
}
# ruleset_want <patterns>
ruleset_want() {
  local includes
  includes=$(printf '%s\n' "$1" | sed 's|^|refs/tags/|' | LC_ALL=C sort | paste -sd, -)
  echo "tag active $includes creation,deletion,update RepositoryRole:5:always"
}
check_ruleset() {
  local id have want patterns
  read_tag_patterns || return 2
  want=$(ruleset_want "$patterns")
  id=$(ruleset_id 2>&1) || { detail=$id; return 2; }
  if [ -z "$id" ]; then detail="no ruleset named \"$ruleset_name\""; return 1; fi
  have=$(gh api "repos/$repo/rulesets/$id" --jq '[.target, .enforcement,
      (.conditions.ref_name.include | sort | join(",")),
      ([.rules[].type] | sort | join(",")),
      ([.bypass_actors[] | "\(.actor_type):\(.actor_id):\(.bypass_mode)"] | sort | join(","))]
      | join(" ")' 2>&1) || { detail=$have; return 2; }
  [ "$have" = "$want" ] && return 0
  detail="have \"$have\", want \"$want\""; return 1
}
fix_ruleset() {
  local id includes patterns method=POST path="repos/$repo/rulesets"
  read_tag_patterns || return 1
  includes=$(printf '%s\n' "$patterns" | sed 's|.*|"refs/tags/&"|' | paste -sd, -)
  id=$(ruleset_id 2>&1) || { detail=$id; return 1; }
  if [ -n "$id" ]; then method=PUT; path="$path/$id"; fi
  gh_set api -X "$method" "$path" --input - <<JSON
{
  "name": "$ruleset_name",
  "target": "tag",
  "enforcement": "active",
  "conditions": {"ref_name": {"include": [$includes], "exclude": []}},
  "rules": [{"type": "creation"}, {"type": "update"}, {"type": "deletion"}],
  "bypass_actors": [{"actor_id": 5, "actor_type": "RepositoryRole", "bypass_mode": "always"}]
}
JSON
}

# --- Release environment: only release tags deploy to it ---------------------
env_name=release
env_api="repos/$repo/environments/$env_name"
env_policies_api="$env_api/deployment-branch-policies"
check_environment() {
  local have policies want patterns
  read_tag_patterns || return 2
  want="false true $(printf '%s\n' "$patterns" | sed 's|^|tag:|' | LC_ALL=C sort | paste -sd, -)"
  if ! have=$(gh api "$env_api" --jq '.deployment_branch_policy
      | "\(.protected_branches) \(.custom_branch_policies)"' 2>&1); then
    case $have in
      *"Not Found"*) detail="no environment named \"$env_name\""; return 1 ;;
      *) detail=$have; return 2 ;;
    esac
  fi
  if [ "$have" = "false true" ]; then
    policies=$(gh api "$env_policies_api?per_page=100" \
      --jq '[.branch_policies[] | "\(.type):\(.name)"] | sort | join(",")' 2>&1) || { detail=$policies; return 2; }
    have="$have $policies"
  fi
  [ "$have" = "$want" ] && return 0
  detail="have \"$have\", want \"$want\""; return 1
}
# PUT only a missing or unrestricted environment, sending its reviewers,
# wait timer and admin bypass back (GitHub doesn't say what a PUT drops).
# Then replace every deployment policy with the tag patterns.
fix_environment() {
  local body ids id pattern patterns
  read_tag_patterns || return 1
  # shellcheck disable=SC2016  # $r is jq's
  body=$(gh api "$env_api" --jq '(.protection_rules // []) as $r
      | if .deployment_branch_policy.protected_branches == false
           and .deployment_branch_policy.custom_branch_policies == true then empty
        else {
          wait_timer: ([$r[] | select(.type == "wait_timer") | .wait_timer] | first // 0),
          prevent_self_review: ([$r[] | select(.type == "required_reviewers") | .prevent_self_review] | first // false),
          reviewers: [$r[] | select(.type == "required_reviewers") | .reviewers[] | {type, id: .reviewer.id}],
          can_admins_bypass: (.can_admins_bypass != false),
          deployment_branch_policy: {protected_branches: false, custom_branch_policies: true}
        } end' 2>&1) || case $body in
    *"Not Found"*) body='{"deployment_branch_policy": {"protected_branches": false, "custom_branch_policies": true}}' ;;
    *) detail=$body; return 1 ;;
  esac
  if [ -n "$body" ]; then
    gh_set api -X PUT "$env_api" --input - <<<"$body" || return 1
  fi
  ids=$(gh api "$env_policies_api?per_page=100" --jq '.branch_policies[].id' 2>&1) || { detail=$ids; return 1; }
  for id in $ids; do
    gh_set api -X DELETE "$env_policies_api/$id" </dev/null || return 1
  done
  while IFS= read -r pattern; do
    gh_set api -X POST "$env_policies_api" -f name="$pattern" -f type=tag </dev/null || return 1
  done <<<"$patterns"
}

# --- Immutable releases -------------------------------------------------------
# release.yml attaches every archive in the one call that publishes the
# release, which is what lets this be on. GitHub applies the PUT a moment
# after it returns, so a read straight after it can still say off.
check_immutable_releases() {
  local out
  out=$(gh api "repos/$repo/immutable-releases" --jq .enabled 2>&1) || { detail=$out; return 2; }
  [ "$out" = true ] && return 0
  detail="off"; return 1
}
fix_immutable_releases() { gh_set api -X PUT "repos/$repo/immutable-releases"; }

# --- Every required check has something that reports it ----------------------
# A required check that never reports holds every PR forever, so main is
# protected only once each of them has reported on the newest commit a
# push to main ran CI on. That is often not HEAD, since a [skip ci] commit
# runs nothing, and a scheduled or dispatched run on HEAD runs only some
# of the jobs. No older commit stands in when it lacks a name, since an
# older one may still carry a name a renamed job no longer reports. Main
# never runs the auto-merge checks, so they are matched against the
# workflow's job names instead, for the same reason.

# Sets ci_sha to the newest commit a push run on main was made for (empty
# when there is none) and ci_names to the name of every check run on it,
# or returns 1 with $detail set.
ci_runs_on_main() {
  ci_sha=$(gh api "repos/$repo/actions/runs?branch=main&event=push&per_page=1" \
    --jq '.workflow_runs[0].head_sha // empty' 2>&1) || { detail=$ci_sha; return 1; }
  [ -n "$ci_sha" ] || return 0
  ci_names=$(gh api "repos/$repo/commits/$ci_sha/check-runs?per_page=100" \
    --jq '.check_runs[].name' 2>&1) || { detail=$ci_names; return 1; }
}
auto_merge_job_names() {
  if [ -f "$auto_merge_wf" ]; then sed -n 's/^    name: //p' "$auto_merge_wf"; fi
}
check_reported() {
  local missing
  ci_runs_on_main || return 2
  if [ -z "$ci_sha" ]; then
    detail="no push to main has run CI (none yet, or Actions is off); push main without [skip ci], or wait for the first push's runs to start"
    return 1
  fi
  missing=$(main_checks | missing_from "$ci_names")
  if [ -n "$missing" ]; then
    detail="never reported on ${ci_sha:0:7}, the newest commit a push to main ran CI on: $missing; if its runs are still starting, wait and rerun, or fix the list in this script"
    return 1
  fi
  missing=$(auto_merge_checks | missing_from "$(auto_merge_job_names)")
  [ -z "$missing" ] && return 0
  detail="no job in $auto_merge_wf is named: $missing; fix the list in this script"; return 1
}

# --- Branch protection on main --------------------------------------------------
protection_want() {
  echo "$(required_checks | LC_ALL=C sort | paste -sd'|' -) false false false false true false"
}
check_protection() {
  local have want
  want=$(protection_want)
  if ! have=$(gh api "repos/$repo/branches/main/protection" --jq '[
      ((.required_status_checks.checks // []) | map(.context) | sort | join("|")),
      .required_status_checks.strict,
      .enforce_admins.enabled,
      .allow_force_pushes.enabled,
      .allow_deletions.enabled,
      .required_conversation_resolution.enabled,
      (.required_pull_request_reviews != null)
    ] | map(tostring) | join(" ")' 2>&1); then
    case $have in
      *"Branch not protected"*) detail="main is not protected"; return 1 ;;
      *) detail=$have; return 2 ;;
    esac
  fi
  [ "$have" = "$want" ] && return 0
  detail="have \"$have\", want \"$want\""; return 1
}
fix_protection() {
  local checks rc=0
  check_reported || rc=$?
  case $rc in
    0) ;;
    1) detail="waits on every required check to have something that reports it (the line above)"; return 3 ;;
    *) return 1 ;;
  esac
  checks=$(required_checks | sed 's|.*|{"context": "&"}|' | paste -sd, -)
  gh_set api -X PUT "repos/$repo/branches/main/protection" --input - <<JSON
{
  "required_status_checks": {"strict": false, "checks": [$checks]},
  "enforce_admins": false,
  "required_pull_request_reviews": null,
  "restrictions": null,
  "required_linear_history": false,
  "allow_force_pushes": false,
  "allow_deletions": false,
  "required_conversation_resolution": true
}
JSON
}

# --- Merge App: the two Dependabot secrets -------------------------------------
# Given the App's flags (which need --apply), the secrets are written even
# when both exist (run_item's `force`), so a new key can be rolled out to
# every repo before the old one is deleted on the App's page.
check_app_secrets() {
  local out missing
  out=$(gh secret list --app dependabot --json name --jq '.[].name' 2>&1) || { detail=$out; return 2; }
  missing=$(printf '%s\n' AUTOMERGE_APP_CLIENT_ID AUTOMERGE_APP_PRIVATE_KEY | missing_from "$out")
  [ -z "$missing" ] && return 0
  detail="missing Dependabot secrets: $missing"; return 1
}
fix_app_secrets() {
  if [ -z "$app_client_id" ]; then
    detail="missing; install the merge App on this repo, then pass --app-client-id and --app-key"
    return 3
  fi
  gh_set secret set AUTOMERGE_APP_CLIENT_ID --app dependabot --body "$app_client_id" || return 1
  gh_set secret set AUTOMERGE_APP_PRIVATE_KEY --app dependabot <"$app_key"
}

echo "$repo ($mode)"
run_item "Issues on" check_issues fix_issues
run_item "Allow auto-merge, delete head branches" check_pr_settings fix_pr_settings
run_item "Secret scanning and push protection" check_secret_scanning fix_secret_scanning
run_item "Private vulnerability reporting" check_private_reporting fix_private_reporting
run_item "Dependabot alerts" check_alerts fix_alerts
run_item "Dependabot security updates" check_security_updates fix_security_updates
run_item "CodeQL default setup" check_codeql fix_codeql async
run_item "Ruleset \"$ruleset_name\" on release.yml's tags" check_ruleset fix_ruleset
run_item "Environment \"$env_name\" deploys only release.yml's tags" check_environment fix_environment
run_item "Immutable releases" check_immutable_releases fix_immutable_releases async
run_item "Required checks: reported on main, or auto-merge jobs" check_reported ""
run_item "Branch protection on main" check_protection fix_protection
run_item "Merge App secrets (Dependabot)" check_app_secrets fix_app_secrets "${app_client_id:+force}"
report manual "Merge App installed on this repo: the App's page > Install App (gh's token cannot read installations)"
report manual "Dependabot malware alerts: Settings > Security and quality > Advanced Security > Dependabot > Malware alerts"
exit $status
