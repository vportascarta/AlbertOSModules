#!/bin/sh
# Compile les modules et les copie dans le dossier donné (modules/dist par défaut).
# Les modules « essai » et « demo » ne sont jamais copiés.
set -eu
racine=$(cd "$(dirname "$0")/.." && pwd)
destination=${1:-$racine/modules/dist}
cargo build --manifest-path "$racine/modules/Cargo.toml" --release --target wasm32-wasip2
mkdir -p "$destination"
for dossier in "$racine"/modules/*/Cargo.toml; do
    module=$(basename "$(dirname "$dossier")")
    # « essai » et « demo » ne vont jamais sur un appareil.
    case $module in essai | demo) continue ;; esac
    fichier=$(echo "$module" | tr - _).wasm
    # Copie puis renommage : l'appareil ne doit pas lire un fichier incomplet.
    cp "$racine/modules/target/wasm32-wasip2/release/$fichier" "$destination/.$module.tmp"
    mv "$destination/.$module.tmp" "$destination/$module.wasm"
done
ls -l "$destination"/*.wasm
