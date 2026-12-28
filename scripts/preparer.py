#!/usr/bin/env python3
"""Prépare la publication d'un module.

    scripts/preparer.py NOM...

Contrôle les versions, compile, relit le module avec le vrai hôte, signe sa fiche, puis
range les deux dans modules/dist/prets et pose l'étiquette NOM-vX.Y.Z. Rien ne part en
ligne : c'est le magasin qui vient les prendre.
"""
import datetime
import json
import shutil
import subprocess
import sys

import version as versions
from fiche import fiche

RACINE = versions.RACINE
PRETS = RACINE / "modules/dist/prets"


def lancer(*commande, **options):
    return subprocess.run(commande, cwd=RACINE, check=True, text=True, **options)


noms = sys.argv[1:]
if not noms or set(noms) - set(versions.modules()):
    sys.exit(__doc__)
problemes = [p for nom in versions.modules() for p in versions.controler(nom)]
if problemes:
    sys.exit("\n".join(problemes))
if versions.git("status", "--porcelain"):
    sys.exit("Commite d'abord : l'étiquette désigne ce qui est publié.")
deja = [nom for nom in noms if versions.publiee(nom) == versions.actuelle(nom)]
if deja:
    sys.exit(f"Déjà publié : {', '.join(deja)}")
lancer("scripts/build-modules.sh", *noms, stdout=subprocess.DEVNULL)
if versions.git("status", "--porcelain"):
    sys.exit("La compilation a changé des fichiers, comme Cargo.lock : commite-les.")
PRETS.mkdir(parents=True, exist_ok=True)
for ancien in PRETS.iterdir():
    ancien.unlink()
for nom in noms:
    numero = versions.actuelle(nom)
    compile_ = RACINE / f"modules/dist/{nom}.wasm"
    faite = fiche(compile_)
    if faite["version"] != numero:
        sys.exit(f"{nom} : le fichier annonce {faite['version']} et non {numero}")
    if not faite["signature"]:
        print(f"{nom} : non signé, faute de clé ; il ne se mettra pas à jour seul (scripts/gen-keys.sh modules, dans AlbertOSCore)")
    faite |= {
        "fichier": f"{nom}-{numero}.wasm",
        "date": datetime.date.today().isoformat(),
        "nouveautes": versions.nouveautes(nom),
        "guide": {l: f"https://github.com/vportascarta/AlbertOSModules/blob/master/modules/{nom}/{versions.lisezmoi(l)}" for l in versions.LANGUES},
        "images": [],
    }
    # Écrans de ses widgets, faits avec scripts/essayer-module.sh --image.
    for rang, image in enumerate(sorted((RACINE / f"modules/{nom}/images").glob("*.png")), 1):
        faite["images"].append(f"{nom}-{numero}-{rang}.png")
        shutil.copy(image, PRETS / faite["images"][-1])
    shutil.copy(compile_, PRETS / faite["fichier"])
    (PRETS / f"{nom}-{numero}.json").write_text(json.dumps(faite, ensure_ascii=False, indent=2) + "\n")
# En dernier : une étiquette posée empêche de publier un autre fichier sous le même numéro.
for nom in noms:
    lancer("git", "tag", f"{nom}-v{versions.actuelle(nom)}")
print(f"Prêt dans {PRETS} : le magasin n'a plus qu'à les prendre.")
