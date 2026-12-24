#!/bin/sh
# Compile un module et l'essaie sans appareil, avec le vrai hôte :
#   scripts/essayer-module.sh NOM [options] [outil 'arguments JSON']
#   scripts/essayer-module.sh meteo --reglage city=Québec --image /tmp/meteo.png forecast '{}'
# Il joint pour vrai les hôtes que le module déclare. Options : voir docs/modules.md.
set -eu
nom=${1:?usage : scripts/essayer-module.sh nom [options] [outil json]}
shift
racine=$(cd "$(dirname "$0")/.." && pwd)
cargo build --quiet --manifest-path "$racine/modules/Cargo.toml" -p "$nom" --release --target wasm32-wasip2
cargo build --quiet --release --manifest-path "$racine/Cargo.toml" -p albertos-demo
fichier=$racine/modules/target/wasm32-wasip2/release/$(echo "$nom" | tr - _).wasm
exec "$racine/target/release/albertos-demo" module "$fichier" "$@"
