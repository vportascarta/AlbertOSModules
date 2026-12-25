# À lire avec « . », une fois « racine » connue : met dans « albertos » le programme à
# utiliser. Celui de ALBERTOS, sinon celui du dépôt AlbertOSCore voisin, sinon l'installé.
albertos=${ALBERTOS:-}
if [ -z "$albertos" ] && [ -f "$racine/../AlbertOSCore/Cargo.toml" ]; then
    cargo build --quiet --release --manifest-path "$racine/../AlbertOSCore/Cargo.toml" -p albertos
    albertos=$racine/../AlbertOSCore/target/release/albertos
fi
albertos=${albertos:-$(command -v albertos)} || { echo "Programme albertos introuvable : donne-le dans ALBERTOS." >&2; exit 1; }
