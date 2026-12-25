#!/bin/sh
# Contrôle tout avant de commiter ou de publier : versions et nouveautés, mise en forme,
# règles, essais de chaque module, puis essais dans le vrai hôte. Demande le dépôt AlbertOSCore.
#   scripts/verifier.sh              tout
#   scripts/verifier.sh --internet   aussi la météo réelle
set -eu
cd "$(dirname "$0")/.."
suite=
[ "${1:-}" != --internet ] || suite="-- --include-ignored"
scripts/version.py
cmp -s wit/module.wit ../AlbertOSCore/wit/module.wit ||
    { echo "Le contrat a changé dans AlbertOSCore : cp ../AlbertOSCore/wit/module.wit wit/" >&2; exit 1; }
(
    cd modules
    cargo fmt --check
    cargo clippy --target wasm32-wasip2 -- -D warnings
    cargo test
)
scripts/build-modules.sh
cd outils
cargo fmt --check
cargo clippy --all-targets -- -D warnings
# shellcheck disable=SC2086
cargo test $suite
