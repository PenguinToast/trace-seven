#!/bin/sh
set -eu
export RUST_MIN_STACK="${RUST_MIN_STACK:-8388608}"
# Reuse the optimized dependencies from ./play for the account and game tests.
set -- cargo test --locked --release --manifest-path rust/Cargo.toml -p trace7-server --bin trace7-server
"$@" -- --test-threads=3

# Match the server selection in deploy/Dockerfile. CI also checks the database
# crate. Other ignored tests require seeds or comparison drivers.
./postgres run "$@" -- native:: --ignored --test-threads=2 \
    --skip compare_library_decks --skip seeded::openings --skip checkpoint_policy_comparison \
    --skip independent_traces
