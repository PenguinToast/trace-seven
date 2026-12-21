#!/bin/bash
# Reconstruct the exact two-access experiments from committed code.
set -euo pipefail
repo=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
out=$(cd "${1:?Pass an empty output directory}" && pwd)
if test -n "$(ls -A "$out")"; then
  echo 'The output directory must be empty.' >&2
  exit 1
fi

export_game_sources() {
  mkdir "$out/$1"
  git -C "$repo" archive "$2" game ':!game/public' ':!game/data/faceArchive' |
    tar -xf - -C "$out/$1"
}

export_game_sources fixed 970b84768
export_game_sources first 6bf3ee631
export_game_sources final bf6001b2e
cp "$out/first/game/engine/projection.ts" "$out/fixed/game/engine/"

# A concurrent install-location refactor landed after the sample freeze.
# Apply only the policy change to the sources used for the experiment.
git -C "$repo" diff 4fc6c32d4^ 4fc6c32d4 -- game/ai game/tests/ai |
  (cd "$out/final" && git apply -)
printf '%s\n' "$out"
