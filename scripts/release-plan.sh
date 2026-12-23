#!/bin/sh
# Next release from the conventional commits since the last vX.Y.Z tag: prints its version (nothing = no release) and writes notes to $1.
# feat = minor, fix / perf = patch, breaking (`!` or a BREAKING CHANGE footer) = major, but minor while at 0.x.
# Without any tag, the first release has the version in Cargo.toml. Never tags or changes a file besides $1.
set -eu
NOTES=${1:-/dev/null}
LAST=$(git tag --merged HEAD --list 'v[0-9]*.[0-9]*.[0-9]*' --sort=-v:refname | grep -Ex 'v[0-9]+\.[0-9]+\.[0-9]+' | head -1 || true)
RANGE=${LAST:+$LAST..}HEAD
subjects() { git log --no-merges --format=%s "$RANGE"; }
TYPE='(\([^)]*\))?'
has() { subjects | grep -Eq "$1"; }

BUMP=
if has "^(fix|perf)$TYPE!?: "; then BUMP=patch; fi
if has "^feat$TYPE!?: "; then BUMP=minor; fi
if has "^[a-z]+$TYPE!: " || git log --no-merges --format=%b "$RANGE" | grep -Eq '^BREAKING[ -]CHANGE: '; then BUMP=major; fi
[ -n "$BUMP" ] || exit 0

if [ -z "$LAST" ]; then
    VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
else
    IFS=. read -r MAJOR MINOR PATCH <<V
${LAST#v}
V
    if [ $BUMP = major ] && [ "$MAJOR" = 0 ]; then BUMP=minor; fi
    case $BUMP in
        major) VERSION=$((MAJOR + 1)).0.0 ;;
        minor) VERSION=$MAJOR.$((MINOR + 1)).0 ;;
        patch) VERSION=$MAJOR.$MINOR.$((PATCH + 1)) ;;
    esac
fi

# "feat(island): lyrics light up" -> "- **island:** lyrics light up"
section() {
    LINES=$(subjects | grep -E "^($2)$TYPE!?: " | sed -E 's/^[a-z]+\(([^)]*)\)!?: /- **\1:** /; s/^[a-z]+!?: /- /' || true)
    [ -z "$LINES" ] || printf '## %s\n%s\n\n' "$1" "$LINES"
}
{
    section New feat
    section Fixed fix
    section Faster perf
    cat <<TEXT
## Install
- **Ubuntu 24.04+ (x86-64):** \`sudo apt install ./dockplus_${VERSION}_amd64.deb\`, log out and in, then
  \`gnome-extensions enable dockplus@gaming-rf.github.io\`.
- **Other Linux, COSMIC:** clone the repository and run \`./install.sh --deps\`.
- The \`.shell-extension.zip\` is the GNOME extension alone; it needs the DockPlus daemon.
TEXT
} > "$NOTES"
echo "$VERSION"
