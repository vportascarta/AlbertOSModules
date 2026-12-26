#!/bin/sh
# Compile les modules nommés, ou tous, dans modules/dist : scripts/build-modules.sh [NOM...]
# Chaque dossier sait se compiler, dans son langage : voir son compiler.sh.
set -eu
racine=$(cd "$(dirname "$0")/.." && pwd)
destination=$racine/modules/dist
mkdir -p "$destination"
if [ $# -eq 0 ]; then
    for script in "$racine"/modules/*/compiler.sh; do set -- "$@" "$(basename "$(dirname "$script")")"; done
fi
for nom; do
    [ -x "$racine/modules/$nom/compiler.sh" ] || { echo "Module inconnu : $nom" >&2; exit 1; }
    echo "Compile $nom" >&2
    # À côté puis renommé : personne ne lit un fichier incomplet.
    "$racine/modules/$nom/compiler.sh" "$destination/.$nom.tmp"
    mv "$destination/.$nom.tmp" "$destination/$nom.wasm"
done
