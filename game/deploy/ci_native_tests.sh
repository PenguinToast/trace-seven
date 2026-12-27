#!/bin/sh
# Apply the same package selections to compilation and both test runs.
set -eu
manifest=$1
target=$2
shift 2

suite() {
    cargo test --jobs 2 --manifest-path "$manifest" --target-dir "$target" \
        --locked --release -p trace7-server \
        --features trace7-server/native-push,trace7-server/native-metrics,trace7-live/checkpoint,trace7-archive/default \
        --config profile.release.package.trace7-live.opt-level=0 "$@"
}

# Link the production AI, rules and view libraries into the server tests.
# Archive tests need repacking, which also changes the live reader's inputs.
suite -p trace7-database -p trace7-archive -p trace7-assets -p trace7-live \
    -p trace7-catalog -p trace7-formats -p trace7-cards -p trace7-heist -p trace7-view \
    --config profile.release.package.trace7-server.opt-level=0 \
    --lib --bin trace7-server --test recovery "$@"

# A package override affects library dependencies too. Isolate each
# unoptimized unit harness so the AI and sampling tests reuse the shipping rules.
# Keeping the binary-only server in the selection unifies dependency
# features with the first invocation. --lib skips its binary harness.
for package in trace7-ai trace7-sampling trace7-rules; do
    suite -p "$package" --lib --config "profile.release.package.$package.opt-level=0" "$@"
done
