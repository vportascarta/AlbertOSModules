#!/bin/sh
# Crée, compile et essaie le module d'exemple de chaque langage, dans son propre dossier. Joint canada-holidays.ca.
#   scripts/essayer-exemples.sh [rust] [javascript] [python]
# Il faut cargo, npm, et python3 avec venv ; COMPONENTIZE_PY remplace ce dernier.
set -eu
racine=$(cd "$(dirname "$0")/.." && pwd)
[ $# -gt 0 ] || set -- rust javascript python
# Les messages du banc d'essai, cherchés plus bas, suivent la langue du système.
export LC_ALL=fr_CA.UTF-8
. "$racine/scripts/programme.sh"
essai=$(mktemp -d)
trap 'rm -rf "$essai"' EXIT
for langage; do
    "$racine/scripts/nouveau-projet.sh" "$langage" "$essai/$langage" > /dev/null
    cd "$essai/$langage"
    fichier=jours-feries.wasm
    case $langage in
        rust)
            cargo test --quiet
            cargo build --quiet --release --target wasm32-wasip2
            fichier=target/wasm32-wasip2/release/jours_feries.wasm
            ;;
        javascript) npm install --silent && npm run --silent build ;;
        python)
            if [ -z "${COMPONENTIZE_PY:-}" ]; then
                python3 -m venv .venv
                .venv/bin/pip install --quiet -r requirements.txt
            fi
            "${COMPONENTIZE_PY:-.venv/bin/componentize-py}" -d wit/module.wit -w module \
                componentize --stub-wasi module -o "$fichier"
            ;;
    esac
    echo "== $langage : $(du -h "$fichier" | cut -f1)"
    "$albertos" module "$fichier" --reglage province=QC next_holidays | grep -A1 'Résumé\|"type"\|fonctionne'
    for langue in en es it pt; do
        "$albertos" module "$fichier" --langue $langue --reglage province=QC next_holidays | grep 'Résumé'
    done
done
