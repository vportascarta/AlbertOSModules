#!/usr/bin/env python3
"""Version et nouveautés de chaque module.

    scripts/version.py NOM X.Y.Z   change la version, et refait CHANGELOG.md
    scripts/version.py             contrôle tous les modules

Les nouveautés s'écrivent dans modules/NOM/nouveautes.json, dans les cinq langues.
CHANGELOG.md et la page du magasin en sont tirés : ne les modifie pas à la main.
Un module changé depuis sa dernière publication (étiquette NOM-vX.Y.Z) doit avoir une
nouvelle version. La règle des numéros est dans AGENTS.md.
"""
import json
import pathlib
import re
import subprocess
import sys

RACINE = pathlib.Path(__file__).resolve().parent.parent
LANGUES = ("fr", "en", "es", "it", "pt")
VERSION = re.compile(r'^version = "(\d+\.\d+\.\d+)"$', re.M)


def git(*arguments):
    return subprocess.run(["git", "-C", RACINE, *arguments], check=True, capture_output=True, text=True).stdout


def nombres(version):
    return tuple(map(int, version.split(".")))


def modules():
    return sorted(p.parent.name for p in (RACINE / "modules").glob("*/Cargo.toml"))


def actuelle(nom):
    trouvee = VERSION.search((RACINE / f"modules/{nom}/Cargo.toml").read_text())
    return trouvee[1] if trouvee else sys.exit(f"{nom} : version absente de Cargo.toml")


def nouveautes(nom):
    fichier = RACINE / f"modules/{nom}/nouveautes.json"
    return json.loads(fichier.read_text()) if fichier.exists() else {}


def journal(nom):
    """CHANGELOG.md, tiré des nouveautés."""
    page = [f"# Nouveautés de {nom}\n\nÉcrit par `scripts/version.py` d'après `nouveautes.json`.\n"]
    for version, textes in nouveautes(nom).items():
        page.append(f"## {version}\n\n" + "".join(f"- {ligne}\n" for ligne in textes.get("fr", [])))
    return "\n".join(page)


def publiee(nom):
    """Dernière version publiée, ou rien."""
    etiquettes = git("tag", "--list", f"{nom}-v*").split()
    versions = [e.removeprefix(f"{nom}-v") for e in etiquettes]
    return max(versions, key=nombres, default=None)


def controler(nom):
    version, notes, erreurs = actuelle(nom), nouveautes(nom), []
    if list(notes) != sorted(notes, key=nombres, reverse=True) or next(iter(notes), None) != version:
        erreurs.append(f"la {version} doit être la première de nouveautes.json, puis les autres, de la plus récente à la plus ancienne")
    for v, textes in notes.items():
        manque = [l for l in LANGUES if not all(textes.get(l) or [""])]
        if manque:
            erreurs.append(f"nouveautés de la {v} à écrire : {', '.join(manque)}")
        elif len({len(textes[l]) for l in LANGUES}) > 1:
            erreurs.append(f"nouveautés de la {v} : pas le même nombre de lignes dans chaque langue")
    fichier = RACINE / f"modules/{nom}/CHANGELOG.md"
    if not erreurs and (not fichier.exists() or fichier.read_text() != journal(nom)):
        erreurs.append(f"CHANGELOG.md n'est pas à jour : scripts/version.py {nom} {version}")
    derniere = publiee(nom)
    if derniere and nombres(version) <= nombres(derniere):
        etiquette = f"{nom}-v{derniere}"
        chemins = [f"modules/{nom}", ":!*/CHANGELOG.md", ":!*/nouveautes.json"]
        change = git("diff", "--name-only", etiquette, "--", *chemins) + git("ls-files", "-o", "--exclude-standard", f"modules/{nom}")
        if change or version != derniere:
            erreurs.append(f"la {derniere} est publiée : monte la version\n    " + "\n    ".join(change.split()))
    return [f"{nom} : {e}" for e in erreurs]


def changer(nom, version):
    if nom not in modules() or not re.fullmatch(r"\d+\.\d+\.\d+", version):
        sys.exit(__doc__)
    avant = actuelle(nom)
    if nombres(version) < nombres(avant):
        sys.exit(f"{version} est plus ancienne que {avant}")
    cargo = RACINE / f"modules/{nom}/Cargo.toml"
    cargo.write_text(VERSION.sub(f'version = "{version}"', cargo.read_text(), count=1))
    # Le verrou suit, sans toucher aux dépendances.
    verrou = RACINE / "modules/Cargo.lock"
    verrou.write_text(re.sub(rf'(name = "{nom}"\nversion = )"[^"]+"', rf'\g<1>"{version}"', verrou.read_text()))
    (RACINE / f"modules/{nom}/CHANGELOG.md").write_text(journal(nom))


if __name__ == "__main__":
    if len(sys.argv) == 3:
        changer(*sys.argv[1:])
    elif len(sys.argv) != 1:
        sys.exit(__doc__)
    problemes = [p for nom in modules() for p in controler(nom)]
    if problemes:
        sys.exit("\n".join(problemes))
    print(", ".join(f"{nom} {actuelle(nom)}" for nom in modules()))
