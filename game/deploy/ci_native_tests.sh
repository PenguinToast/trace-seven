#!/bin/sh
# Apply the same package selections to compilation and both test runs.
set -eu
manifest=$1
target=$2
shift 2

suite() {
    cargo test --jobs 2 --manifest-path "$manifest" --target-dir "$target" \
        --locked --release \
        --features trace7-server/native-push,trace7-server/native-metrics,trace7-live/checkpoint,trace7-archive/default \
        --config profile.release.package.trace7-live.opt-level=0 "$@"
}

# Include every workspace unit harness, even for transitive path members.
# Only the recovery integration suites have fixtures in the release image.
separate='trace7-ai trace7-sampling trace7-rules'
workspace() {
    for package in $separate; do
        set -- --exclude "$package" "$@"
    done
    suite --workspace --lib --bins --test recovery \
        --config profile.release.package.trace7-server.opt-level=0 "$@"
}
workspace "$@"

# A package override affects library dependencies too. Isolate each
# unoptimized unit harness so the AI and sampling tests reuse the shipping rules.
# Keeping the binary-only server in the selection unifies dependency
# features with the first invocation. --lib skips its binary harness.
for package in $separate; do
    suite -p trace7-server -p "$package" --lib --config "profile.release.package.$package.opt-level=0" "$@"
done
