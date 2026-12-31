#!/bin/sh
# Compile un module et l'essaie sans appareil, avec le vrai hôte :
#   scripts/essayer-module.sh NOM [options] [outil 'arguments JSON']
#   scripts/essayer-module.sh meteo --position '{"place":"Québec","country":"CA"}' --image /tmp/meteo.png forecast '{}'
# Il joint pour vrai les hôtes que le module déclare. Options : voir docs/modules.md.
# ALBERTOS désigne le programme à utiliser, sinon celui du dépôt AlbertOSCore voisin.
set -eu
nom=${1:?usage : scripts/essayer-module.sh nom [options] [outil json]}
shift
racine=$(cd "$(dirname "$0")/.." && pwd)
"$racine/scripts/build-modules.sh" "$nom"
. "$racine/scripts/programme.sh"
exec "$albertos" module "$racine/modules/dist/$nom.wasm" "$@"
