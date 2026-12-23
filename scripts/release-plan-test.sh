#!/bin/sh
# Tests release-plan.sh in a throwaway git repository: which commits make a release, and with which version and notes.
set -eu
PLAN=$(cd "$(dirname "$0")" && pwd)/release-plan.sh
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
cd "$T"
git init -q .
c() { git -c user.name=t -c user.email=t@example.com -c commit.gpgsign=false commit -q --allow-empty -m "$@"; }
want() {
    GOT=$(sh "$PLAN" "$T/notes")
    [ "$GOT" = "$1" ] || { echo "FAIL: $2: want '$1', got '$GOT'"; exit 1; }
}
echo 'version = "0.1.0"' > Cargo.toml
c "docs: start";                    want "" "docs alone make no release"
c "feat: one";                      want 0.1.0 "the first release has the Cargo.toml version"
git tag v0.1.0;                     want "" "nothing since the tag"
c "chore: tidy"; c "fixture: no";   want "" "other types make no release"
c 'fix(dock): a `$(tick)` & "quote"'; want 0.1.1 "fix = patch"
grep -qxF -- '- **dock:** a `$(tick)` & "quote"' notes || { echo "FAIL: notes"; cat notes; exit 1; }
grep -q '## New' notes && { echo "FAIL: empty section in the notes"; exit 1; }
c "feat(island): more";             want 0.2.0 "feat = minor"
c "refactor(core)!: gone";          want 0.2.0 "breaking at 0.x = minor"
git tag v0.9.0; git tag v0.10.0; git tag v0.11.0-beta
c "perf: quick";                    want 0.10.1 "tags sort as versions, pre-releases do not count"
git tag v1.2.3; c "fix: x" -m "BREAKING CHANGE: y"; want 2.0.0 "breaking from 1.0 = major"
echo "release-plan: ok"
