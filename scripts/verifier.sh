#!/bin/sh
# Contrôle tout avant de commiter ou de publier : versions et nouveautés, mise en forme,
# règles, essais de chaque module, puis essais dans le vrai hôte. Demande le dépôt AlbertOSCore.
#   scripts/verifier.sh              tout
#   scripts/verifier.sh --internet   aussi les services réels : météo, radios
set -eu
cd "$(dirname "$0")/.."
suite=
[ "${1:-}" != --internet ] || suite="-- --include-ignored"
scripts/version.py
diff -rq wit ../AlbertOSCore/wit >/dev/null &&
    [ "$(readlink wit/module.wit)" = "$(readlink ../AlbertOSCore/wit/module.wit)" ] ||
    { echo "L'API des modules a changé dans AlbertOSCore : cp -a ../AlbertOSCore/wit/. wit/" >&2; exit 1; }
for script in modules/*/verifier.sh; do
    dossier=$(dirname "$script")
    cmp -s wit/module.wit "$dossier/wit/module.wit" ||
        { echo "$dossier suit une autre API : ln -sfn ../../../wit/$(readlink wit/module.wit) $dossier/wit/module.wit, puis monte sa version" >&2; exit 1; }
    echo "== $dossier"
    "$script"
done
scripts/build-modules.sh
cd outils
cargo fmt --check
cargo clippy --all-targets -- -D warnings
# shellcheck disable=SC2086
cargo test $suite
