# Consignes pour les agents et les contributeurs

Modules d'AlbertOS. Le programme est dans le dépôt voisin `AlbertOSCore`, le site et le magasin dans `AlbertOSWebsite`.

## Avant de commencer

Lis le skill `module-albertos`, puis `docs/modules.md`. Lis `rust-guidelines` avant d'écrire ou de relire du Rust. Les textes et commentaires sont en français.

## Versions

Chaque module a son numéro, dans son `Cargo.toml`. **Tout changement d'un module, traductions comprises, monte sa version dans le même commit :**

- **Fonctionnalité ajoutée :** le mineur monte et le correctif revient à zéro (0.2.3 → 0.3.0).
- **Corrections seulement :** le correctif monte (0.2.3 → 0.2.4).
- **Plusieurs changements avant une publication :** une seule version suffit ; complète ses nouveautés.

1. Écris ce qui change pour la personne en tête de `modules/NOM/nouveautes.json`, dans les cinq langues.
2. `scripts/version.py NOM X.Y.Z` change le numéro et refait `CHANGELOG.md`, qui ne se modifie pas à la main.
3. Si le module se sert d'une capacité récente de l'hôte, monte aussi `albertos` dans `describe` : c'est la première version d'AlbertOS où il marche entièrement.

`scripts/version.py`, sans argument, refuse un module changé depuis sa publication sans nouveau numéro, ou une nouveauté non traduite.

## Contrat

`wit/module.wit` est une copie de celui du dépôt `AlbertOSCore`, qui fait foi. S'il manque une capacité à l'hôte, elle s'ajoute d'abord là-bas.

## Git

Commite souvent : un commit par changement cohérent qui passe les contrôles, avec un message qui dit ce qui change et pourquoi. Commence-le par le nom du module.

## Avant de livrer

```sh
scripts/verifier.sh             # versions, règles, tests, essais dans le vrai hôte
scripts/verifier.sh --internet  # aussi la météo réelle
scripts/essayer-exemples.sh     # après un changement de exemples/ ou de wit/ ; npm et python3-venv
```

## Publier

Seulement quand on le demande. `scripts/publier.py NOM` range le module dans `../AlbertOSWebsite/magasin` et pose l'étiquette `NOM-vX.Y.Z`. Commite ensuite dans ce dépôt-là et suis son `AGENTS.md` pour la mise en ligne. La destination reste hors de Git ; l'adresse du site n'est écrite que dans le README.
