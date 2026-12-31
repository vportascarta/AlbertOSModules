#!/usr/bin/env python3
"""Fiche d'un module compilé, telle que la lit le magasin, signée si la clé est là.

    scripts/fiche.py FICHIER.wasm

Le vrai hôte lit le module dans les cinq langues. Rien n'est écrit : la fiche sort en JSON.
"""
import base64
import hashlib
import json
import os
import pathlib
import subprocess
import sys
import tempfile

RACINE = pathlib.Path(__file__).resolve().parent.parent
# Clé des modules et son certificat, créés par « scripts/gen-keys.sh modules » d'AlbertOSCore.
CLES = pathlib.Path(os.environ.get("ALBERTOS_KEYS", pathlib.Path.home() / ".config/albertos/ota"))


def signer(fiche):
    """Certificat et signature de la fiche, en base64 ; vides sans clé. Mêmes lignes que `signature.rs` d'AlbertOSCore."""
    return signer_texte("".join(f"{ligne}\n" for ligne in ("albertos-module-1", fiche["id"], fiche["version"], fiche["contrat"], fiche["sha256"])))


def signer_texte(message):
    """La même chose pour un texte, dont la première ligne dit l'usage."""
    cle, certificat = CLES / "modules.key.pem", CLES / "modules.cert.pem"
    if not cle.exists():
        return {"certificat": "", "signature": ""}
    # openssl veut un vrai fichier pour signer en Ed25519.
    with tempfile.NamedTemporaryFile() as texte:
        texte.write(message.encode())
        texte.flush()
        commande = ["openssl", "pkeyutl", "-sign", "-rawin", "-inkey", str(cle), "-in", texte.name]
        signature = subprocess.run(commande, check=True, stdout=subprocess.PIPE).stdout
    der = subprocess.run(["openssl", "x509", "-in", str(certificat), "-outform", "DER"], check=True, stdout=subprocess.PIPE).stdout
    return {"certificat": base64.b64encode(der).decode(), "signature": base64.b64encode(signature).decode()}


def fiche(fichier):
    commande = ["cargo", "run", "--quiet", "--manifest-path", "outils/Cargo.toml", "--", str(pathlib.Path(fichier).resolve())]
    decrit = subprocess.run(commande, cwd=RACINE, check=True, stdout=subprocess.PIPE, text=True)
    contenu = pathlib.Path(fichier).read_bytes()
    faite = json.loads(decrit.stdout) | {"octets": len(contenu), "sha256": hashlib.sha256(contenu).hexdigest()}
    return faite | signer(faite)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    print(json.dumps(fiche(sys.argv[1]), ensure_ascii=False, indent=2))
