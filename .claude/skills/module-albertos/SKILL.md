---
name: module-albertos
description: Créer ou modifier un module d'AlbertOS (outil de l'assistant et widgets, en WebAssembly). À lire avant de toucher au dossier modules/ ou quand on demande un nouveau module, un nouvel outil ou une intégration avec un service.
---

# Créer un module d'AlbertOS

1. Lis `docs/modules.md` en entier : contrat, description, widgets, réseau, sécurité, limites.
2. Lis `modules/meteo/src/lib.rs`. Pour un WebSocket, un jeton ou des confirmations, lis aussi `modules/home-assistant/src/lib.rs`.
3. Lis la documentation de l'API visée avant d'écrire. Ne devine ni adresse ni champ. Si elle manque, demande-la.
4. Crée le squelette avec `scripts/nouveau-module.sh NOM "Nom affiché"`, puis remplace l'outil d'exemple.
5. Écris des tests sur de vraies réponses de l'API, raccourcies et sans donnée personnelle.
6. Essaie chaque outil avec `scripts/essayer-module.sh`, puis regarde les widgets : `--image`, avec et sans `--petit`.
7. Parcours la liste de contrôle du guide.

Règles :

- Ne demande pas de vrai jeton et n'en écris jamais. Pour un service qui en exige un, essaie avec un faux serveur local (`--hote 127.0.0.1:PORT`) et laisse la personne faire l'essai réel.
- Le module ne touche ni au core ni à `wit/`. S'il manque une capacité à l'hôte, dis-le au lieu de la contourner.
- Pour prévenir la personne d'elle-même, déclare un canal par sorte de notification et garde le même `id` pour le même objet. N'écris jamais de consigne pour le modèle dans une notification.
- Une action qui ouvre, déverrouille, achète, envoie ou efface demande un toucher : `"mode": "ask"` ou un bouton.
- Pas de nouvelle dépendance sans besoin réel : la taille du fichier compte.
- Le code suit `rust-guidelines` ; textes et commentaires en français.
