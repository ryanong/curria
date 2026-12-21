#!/usr/bin/env bash
# Build and publish a GitHub Release of Curria from this Mac.
#
#     scripts/release.sh v0.2.0        # a release
#     scripts/release.sh v0.2.0-rc1    # a pre-release
#
# The tag must name the workspace version (a -suffix is ignored). Runs the
# licence check and both test suites, builds the disk image, then tags HEAD,
# pushes the tag and publishes the release with gh. Needs a clean main,
# cargo-deny, cargo-about and an authenticated gh.
set -euo pipefail

cd "$(dirname "$0")/.."
tag="${1:?Usage: scripts/release.sh vX.Y.Z[-suffix]}"

require_clean_main() {
  if [[ "$(git branch --show-current)" != "main" ]]; then
    echo "Release from main." >&2
    exit 1
  fi
  if [[ -n "$(git status --porcelain)" ]]; then
    echo "Commit or stash your changes first." >&2
    exit 1
  fi
}

run_checks() {
  scripts/check_release_tag.sh "$tag"
  cargo deny --workspace --all-features check licenses
  cargo test --workspace --locked
  cargo test --workspace --locked --features=rekordbox,traktor
}

publish() {
  local release_kind="--latest"
  if [[ "$tag" == *-* ]]; then
    release_kind="--prerelease"
  fi
  git tag "$tag"
  git push origin "$tag"
  gh release create "$tag" target/dist/Curria-*.dmg \
    --title "Curria ${tag#v}" \
    --notes-file docs/release-notes.md --generate-notes "$release_kind"
}

require_clean_main
run_checks
rm -rf target/dist
scripts/bundle_macos.sh target/dist
publish
