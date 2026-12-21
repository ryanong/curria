#!/usr/bin/env bash
# Fail unless a release tag names the workspace version.
#
#     scripts/check_release_tag.sh v0.2.0       # ok when curria-gui is 0.2.0
#     scripts/check_release_tag.sh v0.2.0-rc1   # also ok: the suffix marks a pre-release
set -euo pipefail

cd "$(dirname "$0")/.."
tag="$1"
tag_version="${tag#v}"
tag_version="${tag_version%%-*}"
crate_version="$(cargo metadata --no-deps --format-version 1 \
  | python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"] == "curria-gui"))')"

if [[ "$tag_version" != "$crate_version" ]]; then
  echo "Tag $tag does not match the workspace version $crate_version." >&2
  exit 1
fi
