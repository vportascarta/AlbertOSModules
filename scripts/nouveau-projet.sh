#!/bin/sh
# Crée un module à part, dans son propre dossier, d'après l'exemple d'un langage :
#   scripts/nouveau-projet.sh rust|javascript|python DOSSIER
# Il n'a ensuite besoin que du programme albertos. Pour un module de ce dépôt-ci, en
# Rust : scripts/nouveau-module.sh.
set -eu
racine=$(cd "$(dirname "$0")/.." && pwd)
[ $# -eq 2 ] && [ -d "$racine/exemples/$1" ] || { sed -n 's/^# \{0,1\}//p' "$0" >&2; exit 1; }
# Ne remplace jamais un travail commencé.
[ ! -e "$2" ] || { echo "$2 existe déjà." >&2; exit 1; }
mkdir -p "$2"
# Rien de ce qu'un essai aurait compilé dans l'exemple.
(cd "$racine/exemples/$1" && git ls-files -z | tar -cf - --null -T -) | tar -xf - -C "$2"
mkdir "$2/wit"
cp "$racine/wit/module.wit" "$2/wit/"
echo "Module créé. Compile-le puis essaie-le :"
echo
echo "  cd $2"
case $1 in
    rust)
        printf '/target\n' > "$2/.gitignore"
        echo "  cargo build --release --target wasm32-wasip2"
        echo "  albertos module target/wasm32-wasip2/release/jours_feries.wasm next_holidays"
        ;;
    javascript)
        printf '/node_modules\n*.wasm\n' > "$2/.gitignore"
        echo "  npm install"
        echo "  npm run build"
        echo "  albertos module jours-feries.wasm next_holidays"
        ;;
    python)
        printf '/.venv\n__pycache__\n*.wasm\n' > "$2/.gitignore"
        echo "  python3 -m venv .venv"
        echo "  .venv/bin/pip install -r requirements.txt"
        echo "  .venv/bin/componentize-py -d wit/module.wit -w module componentize --stub-wasi module -o jours-feries.wasm"
        echo "  albertos module jours-feries.wasm next_holidays"
        ;;
esac
