---
name: module-albertos
description: Créer ou modifier un module d'AlbertOS (outil de l'assistant et widgets, en WebAssembly). À lire avant de toucher au dossier modules/ ou quand on demande un nouveau module, un nouvel outil ou une intégration avec un service.
---

# Créer un module d'AlbertOS

1. Lis `docs/modules.md` en entier : API, description, widgets, réseau, base de données, sécurité, limites.
2. Un module d'AlbertOS va dans `modules/`, en Rust sauf demande contraire ; chaque dossier est un projet à part. Pour un module à part ou dans un autre langage, pars de `scripts/nouveau-projet.sh` et saute les étapes 3 et 5.
3. Lis `modules/meteo/src/lib.rs`. Pour un WebSocket, un jeton ou des confirmations, lis aussi `modules/home-assistant/src/lib.rs`.
4. Lis la documentation de l'API visée avant d'écrire. Ne devine ni adresse ni champ. Si elle manque, demande-la.
5. Crée le squelette avec `scripts/nouveau-module.sh NOM "Nom affiché"`, puis remplace l'outil d'exemple.
6. Écris des tests sur de vraies réponses de l'API, raccourcies et sans donnée personnelle.
7. Traduis dans les cinq langues ce que la personne lit, comme dans « Traduire » du guide, et essaie avec `--langue en`.
8. Essaie chaque outil avec `scripts/essayer-module.sh`, puis regarde les widgets : `--image`, avec et sans `--petit`.
9. Écris ses nouveautés, donne-lui sa version (`scripts/version.py`), selon « Versions » d'`AGENTS.md`.
10. Lance `scripts/verifier.sh`, puis parcours la liste de contrôle du guide.

Règles :

- Demande le moins de permissions possible, chacune avec sa raison ; `optional` pour ce dont le module peut se passer. Il ne reçoit jamais un mot de passe : il place une marque (`credentials::marker`).
- Ne demande pas de vrai jeton et n'en écris jamais. Pour un service qui en exige un, essaie avec un faux serveur local (`--hote 127.0.0.1:PORT`) et laisse la personne faire l'essai réel.
- Le module ne touche ni au dépôt `AlbertOSCore` ni à `wit/`. S'il manque une capacité à l'hôte, dis-le au lieu de la contourner.
- Ce qui doit survivre à un redémarrage va dans la base du module (permission `database`). Donne les valeurs par `?`, jamais collées dans l'instruction, et supporte une base vidée.
- Pour prévenir la personne d'elle-même, déclare un canal par sorte de notification et garde le même `id` pour le même objet. N'écris jamais de consigne pour le modèle dans une notification.
- Une action qui ouvre, déverrouille, achète, envoie ou efface demande un toucher : `"mode": "ask"` ou un bouton.
- Pas de nouvelle dépendance sans besoin réel : la taille du fichier compte.
- Le code suit `rust-guidelines` ; textes et commentaires en français.
