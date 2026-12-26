#!/usr/bin/env python3
"""Prépare la publication d'un module dans le magasin du site.

    scripts/publier.py NOM...

Contrôle les versions, compile, relit le module avec le vrai hôte, puis range le fichier et
sa fiche dans le dépôt AlbertOSWebsite (dossier magasin/) et pose l'étiquette NOM-vX.Y.Z.
Rien ne part en ligne : commite ensuite dans AlbertOSWebsite et lance son
scripts/publier.sh. ALBERTOS_SITE désigne ce dépôt s'il n'est pas à côté de celui-ci.
"""
import datetime
import hashlib
import json
import os
import pathlib
import subprocess
import sys

import version as versions

RACINE = versions.RACINE
MAGASIN = pathlib.Path(os.environ.get("ALBERTOS_SITE", RACINE.parent / "AlbertOSWebsite")) / "magasin"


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
if not MAGASIN.is_dir():
    sys.exit(f"Dossier introuvable : {MAGASIN}")
lancer("scripts/build-modules.sh", stdout=subprocess.DEVNULL)
if versions.git("status", "--porcelain"):
    sys.exit("La compilation a changé des fichiers, comme Cargo.lock : commite-les.")
liste = MAGASIN / "modules.json"
catalogue = json.loads(liste.read_text()) if liste.exists() else {}
for nom in noms:
    numero = versions.actuelle(nom)
    compile_ = RACINE / f"modules/dist/{nom}.wasm"
    decrit = lancer("cargo", "run", "--quiet", "--manifest-path", "outils/Cargo.toml", "--", str(compile_), stdout=subprocess.PIPE)
    fiche = json.loads(decrit.stdout)
    if fiche["version"] != numero:
        sys.exit(f"{nom} : le fichier annonce {fiche['version']} et non {numero}")
    # Le magasin range par identifiant : deux auteurs peuvent choisir le même nom.
    identifiant = fiche.get("id")
    if not identifiant:
        sys.exit(f"{nom} : le module ne déclare pas d'identifiant")
    ancienne = catalogue.get(identifiant, {})
    contenu = compile_.read_bytes()
    for ancien in MAGASIN.glob("*.wasm"):
        if ancien.name.startswith(f"{nom}-") and ancien.name == ancienne.get("fichier"):
            ancien.unlink()
    fiche |= {
        "fichier": f"{nom}-{numero}.wasm",
        "octets": len(contenu),
        "sha256": hashlib.sha256(contenu).hexdigest(),
        "date": datetime.date.today().isoformat(),
        "nouveautes": versions.nouveautes(nom),
    }
    (MAGASIN / fiche["fichier"]).write_bytes(contenu)
    catalogue[identifiant] = fiche
liste.write_text(json.dumps(dict(sorted(catalogue.items())), ensure_ascii=False, indent=2) + "\n")
# En dernier : une étiquette posée empêche de republier le même numéro.
for nom in noms:
    lancer("git", "tag", f"{nom}-v{versions.actuelle(nom)}")
print(f"Prêt dans {MAGASIN} : commite, puis scripts/publier.sh du site.")
