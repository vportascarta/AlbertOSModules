#!/bin/sh
# Contrôle ce module : mise en forme, règles et essais.
set -eu
cd "$(dirname "$0")"
cargo fmt --check
cargo clippy --quiet --target wasm32-wasip2 -- -D warnings
cargo test --quiet
