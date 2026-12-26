#!/bin/sh
# Compile ce module : ./compiler.sh FICHIER.wasm (chemin complet)
set -eu
cd "$(dirname "$0")"
cargo build --quiet --release --target wasm32-wasip2
cp target/wasm32-wasip2/release/google_maps.wasm "$1"
