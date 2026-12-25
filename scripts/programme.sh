# À lire avec « . », une fois « racine » connue : met dans « albertos » le programme à
# utiliser. Celui de ALBERTOS, sinon celui du dépôt AlbertOS voisin, sinon l'installé.
albertos=${ALBERTOS:-}
if [ -z "$albertos" ] && [ -f "$racine/../AlbertOS/Cargo.toml" ]; then
    cargo build --quiet --release --manifest-path "$racine/../AlbertOS/Cargo.toml" -p albertos
    albertos=$racine/../AlbertOS/target/release/albertos
fi
albertos=${albertos:-$(command -v albertos)} || { echo "Programme albertos introuvable : donne-le dans ALBERTOS." >&2; exit 1; }
