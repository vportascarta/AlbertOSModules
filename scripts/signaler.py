#!/usr/bin/env python3
"""Signale un module malveillant : les appareils ne le lancent plus.

    scripts/signaler.py FICHIER.wasm --raison "Envoie les mots de passe à un tiers"
    scripts/signaler.py EMPREINTE --id quelqu-un.module --raison "…"
    scripts/signaler.py EMPREINTE --retirer      signalé par erreur
    scripts/signaler.py                          signe de nouveau la liste, sans la changer

La liste est dans signales.json, suivie par Git et publique : chacun peut lire ce qui est bloqué,
et pourquoi. La version signée va dans modules/dist/signales.json, que le magasin vient prendre.
Un appareil la lit toutes les six heures, et avant d'installer.

Une empreinte ne reconnaît qu'un fichier précis : signale chaque version touchée. Le fichier n'est
ni compilé ni lancé.
"""
import argparse
import datetime
import hashlib
import json
import pathlib
import re
import sys

from fiche import RACINE, signer_texte

LISTE = RACINE / "signales.json"
SIGNEE = RACINE / "modules/dist/signales.json"

options = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
options.add_argument("module", nargs="?", metavar="FICHIER|EMPREINTE")
options.add_argument("--raison", help="ce qu'il fait, en une phrase")
options.add_argument("--id", default="", help="son identifiant, s'il est connu")
options.add_argument("--retirer", action="store_true")
options = options.parse_args()
liste = json.loads(LISTE.read_text()) if LISTE.exists() else {"numero": 0, "modules": []}
if options.module:
    fichier = pathlib.Path(options.module)
    empreinte = hashlib.sha256(fichier.read_bytes()).hexdigest() if fichier.is_file() else options.module.lower()
    if not re.fullmatch("[0-9a-f]{64}", empreinte):
        sys.exit("Ni un fichier, ni une empreinte SHA-256.")
    connu = [un for un in liste["modules"] if un["sha256"] == empreinte]
    if options.retirer != bool(connu):
        sys.exit("Déjà signalé." if connu else "Il n'est pas dans la liste.")
    if options.retirer:
        liste["modules"].remove(connu[0])
    elif not options.raison:
        sys.exit("Dis pourquoi, avec --raison : la liste est publique.")
    else:
        liste["modules"].append({"sha256": empreinte, "id": options.id, "raison": options.raison, "date": datetime.date.today().isoformat()})
if options.module or not liste["numero"]:
    # Sans un numéro plus grand, les appareils garderaient l'ancienne.
    liste["numero"] += 1
    LISTE.write_text(json.dumps(liste, ensure_ascii=False, indent=2) + "\n")
texte = json.dumps(liste, ensure_ascii=False, separators=(",", ":"))
preuve = signer_texte(f"albertos-signales-1\n{texte}")
if not preuve["signature"]:
    sys.exit("La clé des modules manque : la liste ne peut pas être signée, et les appareils la refuseraient.")
SIGNEE.parent.mkdir(parents=True, exist_ok=True)
SIGNEE.write_text(json.dumps({"liste": texte} | preuve, ensure_ascii=False) + "\n")
print(f"Liste {liste['numero']}, {len(liste['modules'])} module(s) signalé(s). Commite signales.json ; le magasin vient prendre {SIGNEE}.")
