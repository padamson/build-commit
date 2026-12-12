#!/usr/bin/env bash
# Each publishable crate must require each workspace sibling at that
# sibling's full current version (`^0.4.1` or `0.4.1`, not `0.4` or
# `~0.4.1`).
#
# A stale `version = "0.4.0"` on a path dependency publishes a 0.4.1 that a
# consumer can build against the old sibling, which fails if 0.4.1 uses
# anything the sibling added. Cargo itself refuses the stale line only
# across an incompatible bump (a minor one on 0.x, a major one from 1.0).
#
# Every publishable crate is checked, whatever its version, because a tag
# releases every crate whose version is not yet on crates.io, not only the
# crates at the tag's version. A crate the next tag will not release must
# still have its line moved by hand, as `cargo release` would do.
#
# The prek hook and `test.yml` run this on the commit that leaves a line
# stale, so that commit fails rather than the release tag. `release.yml`
# runs it again on the tag as the backstop.
#
# Dev-dependencies are left out: a consumer never resolves them, and
# publishing strips one that has no version. Build metadata (`+build`) is
# dropped from the sibling's version before comparing, since cargo drops it
# from a requirement. No-op in a single-crate repo.
set -euo pipefail
cd "$(dirname "$0")/.."

command -v jq > /dev/null || { echo "check-sibling-reqs.sh needs jq on PATH" >&2; exit 1; }

cargo metadata --no-deps --format-version 1 | jq -r -e '
  (.packages | map({(.name): (.version | sub("\\+.*$"; ""))}) | add) as $ver
  | [ .packages[] | select(.publish != []) as $p
      | $p.dependencies[]
      | select(.path != null and .kind != "dev" and $ver[.name] != null)
      | select((.req | ltrimstr("^") | ltrimstr("=")) != $ver[.name])
      | "\($p.name) requires \(.name) \(.req), which is at \($ver[.name])" ]
  | unique
  | if length > 0 then (.[] | "::error::" + .), false
    else "every workspace sibling is required at its full current version" end'
