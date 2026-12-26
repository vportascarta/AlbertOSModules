# Consignes pour les agents et les contributeurs

Modules d'AlbertOS. Le programme est dans le dépôt voisin `AlbertOSCore`, le site et le magasin dans un troisième dépôt, privé.

## Avant de commencer

Lis le skill `module-albertos`, puis `docs/modules.md`. Lis `rust-guidelines` avant d'écrire ou de relire du Rust. Les textes et commentaires sont en français.

## Versions

Chaque module a son numéro, dans son `Cargo.toml` ou l'équivalent de son langage. **Tout changement d'un module, traductions comprises, monte sa version dans le même commit :**

- **Fonctionnalité ajoutée :** le mineur monte et le correctif revient à zéro (0.2.3 → 0.3.0).
- **Corrections seulement :** le correctif monte (0.2.3 → 0.2.4).
- **Plusieurs changements avant une publication :** une seule version suffit ; complète ses nouveautés.

1. Écris ce qui change pour la personne en tête de `modules/NOM/nouveautes.json`, dans les cinq langues.
2. `scripts/version.py NOM X.Y.Z` change le numéro et refait `CHANGELOG.md`, qui ne se modifie pas à la main.

`scripts/version.py`, sans argument, refuse un module changé depuis sa publication sans nouveau numéro, ou une nouveauté non traduite.

Le mode d'emploi, `README.md` et ses traductions (`README.en.md`, `.es`, `.it`, `.pt`), dit à la personne comment régler et utiliser le module : tiens-le à jour dans les cinq langues, avec les noms exacts des réglages. Le magasin y mène. Le changer seul ne monte pas la version.

## Un dossier, un projet

Chaque dossier de `modules/` est indépendant et peut avoir son langage. Ne partage ni code, ni dépendances, ni réglages de compilation entre eux, seulement les fichiers de `wit/versions/`, par un lien : les scripts ne connaissent que `compiler.sh`, `verifier.sh`, `wit/` et `nouveautes.json`.

## API des modules

`wit/` est une copie de celui du dépôt `AlbertOSCore`, qui fait foi : une version par fichier dans `wit/versions/`, et `wit/module.wit`, un lien vers celle en cours. S'il manque une capacité à l'hôte, elle s'ajoute d'abord là-bas. L'API est en bêta (v1.beta1) : à chaque nouvelle bêta, reprends le dossier (`cp -a ../AlbertOSCore/wit/. wit/`), mène le lien `modules/NOM/wit/module.wit` de chaque module à cette version, recompile tous les modules et monte leur version. Rien d'autre ne dit quel AlbertOS il leur faut.

## Git

Commite souvent : un commit par changement cohérent qui passe les contrôles, avec un message qui dit ce qui change et pourquoi. Commence-le par le nom du module.

## Avant de livrer

```sh
scripts/verifier.sh             # versions, règles, tests, essais dans le vrai hôte
scripts/verifier.sh --internet  # aussi la météo réelle
scripts/essayer-exemples.sh     # après un changement de exemples/ ou de wit/ ; npm et python3-venv
```

## Publier

Seulement quand on le demande. Suis le skill `publier-module` : `scripts/preparer.py NOM` compile le module, le signe et pose l'étiquette `NOM-vX.Y.Z`. La mise en ligne se fait depuis le dépôt du site, qui vient le prendre. La destination reste hors de Git ; l'adresse du site n'est écrite que dans le README.
