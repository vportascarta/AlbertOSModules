#!/usr/bin/env python3
"""Prépare la publication d'un module dans le magasin du site.

    scripts/publier.py NOM...

Contrôle les versions, compile, relit le module avec le vrai hôte, puis range le fichier et
sa fiche dans le dépôt AlbertOSWebsite (dossier magasin/) et pose l'étiquette NOM-vX.Y.Z.
Rien ne part en ligne : commite ensuite dans AlbertOSWebsite et lance son
scripts/publier.sh. ALBERTOS_SITE désigne ce dépôt s'il n'est pas à côté de celui-ci.
"""
import base64
import datetime
import hashlib
import json
import os
import pathlib
import subprocess
import sys
import tempfile

import version as versions

RACINE = versions.RACINE
MAGASIN = pathlib.Path(os.environ.get("ALBERTOS_SITE", RACINE.parent / "AlbertOSWebsite")) / "magasin"


# Clé des modules et son certificat, créés par « scripts/gen-keys.sh modules » d'AlbertOSCore.
CLES = pathlib.Path(os.environ.get("ALBERTOS_KEYS", pathlib.Path.home() / ".config/albertos/ota"))


def signer(fiche):
    """Certificat et signature de la fiche, en base64 ; vides sans clé. Mêmes lignes que `signature.rs` d'AlbertOSCore."""
    cle, certificat = CLES / "modules.key.pem", CLES / "modules.cert.pem"
    if not cle.exists():
        return {"certificat": "", "signature": ""}
    message = "".join(f"{ligne}\n" for ligne in ("albertos-module-1", fiche["id"], fiche["version"], fiche["contrat"], fiche["sha256"]))
    # openssl veut un vrai fichier pour signer en Ed25519.
    with tempfile.NamedTemporaryFile() as texte:
        texte.write(message.encode())
        texte.flush()
        commande = ["openssl", "pkeyutl", "-sign", "-rawin", "-inkey", str(cle), "-in", texte.name]
        signature = subprocess.run(commande, check=True, stdout=subprocess.PIPE).stdout
    der = subprocess.run(["openssl", "x509", "-in", str(certificat), "-outform", "DER"], check=True, stdout=subprocess.PIPE).stdout
    return {"certificat": base64.b64encode(der).decode(), "signature": base64.b64encode(signature).decode()}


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
lancer("scripts/build-modules.sh", *noms, stdout=subprocess.DEVNULL)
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
    fiche |= signer(fiche)
    if not fiche["signature"]:
        print(f"{nom} : non signé, faute de clé ; il ne se mettra pas à jour seul (scripts/gen-keys.sh modules, dans AlbertOSCore)")
    (MAGASIN / fiche["fichier"]).write_bytes(contenu)
    catalogue[identifiant] = fiche
liste.write_text(json.dumps(dict(sorted(catalogue.items())), ensure_ascii=False, indent=2) + "\n")
# En dernier : une étiquette posée empêche de republier le même numéro.
for nom in noms:
    lancer("git", "tag", f"{nom}-v{versions.actuelle(nom)}")
print(f"Prêt dans {MAGASIN} : commite, puis scripts/publier.sh du site.")
