# Modules d'AlbertOS

Les modules donnent des outils à l'assistant d'AlbertOS et des widgets à son écran. Chacun est un fichier `.wasm` isolé, avec sa propre version, offert dans le magasin du site.

https://albertos.nivtech.app

| Module | Ce qu'il fait | Nouveautés |
| --- | --- | --- |
| [Météo](modules/meteo) | Conditions et prévisions d'Open-Meteo | [CHANGELOG](modules/meteo/CHANGELOG.md) |
| [Home Assistant](modules/home-assistant) | Lumières, capteurs, chauffage, serrures et autres appareils | [CHANGELOG](modules/home-assistant/CHANGELOG.md) |
| [Trajets](modules/trajets) | Lieux, durées de trajet avec le trafic et heure de départ, par Google Maps | [CHANGELOG](modules/trajets/CHANGELOG.md) |

Chaque dossier de `modules/` est un projet indépendant, dans le langage de son choix : il se compile et se contrôle seul, par son `compiler.sh` et son `verifier.sh`.

## Deux dépôts, côte à côte

| Dépôt | Contient |
| --- | --- |
| [AlbertOSCore](https://github.com/vportascarta/AlbertOSCore) | Le programme, l'image et le contrat des modules |
| `AlbertOSModules` | Celui-ci : les modules, leur guide et un exemple par langage |
| https://albertos.nivtech.app | Le site, le guide d'utilisation et le magasin de modules |

Garde les deux dépôts dans le même dossier : les essais utilisent le vrai hôte du dépôt `AlbertOSCore`.

## Commencer

Il faut Rust, un compilateur C, CMake et la cible des modules : `rustup target add wasm32-wasip2`.

| Pour… | Lance |
| --- | --- |
| Créer un module dans ce dépôt | `scripts/nouveau-module.sh horaires "Horaires de bus"`, puis `python` ou `javascript` pour un autre langage que Rust |
| Créer un module à part, en Rust, JavaScript ou Python | `scripts/nouveau-projet.sh python ~/mon-module` |
| L'essayer, sans appareil | `scripts/essayer-module.sh horaires greet '{"name":"Léa"}'` |
| Changer sa version | `scripts/version.py horaires 0.2.0` |
| Tout contrôler | `scripts/verifier.sh` |
| Le préparer pour le magasin, signé | `scripts/preparer.py horaires` |

Le [guide](docs/modules.md) explique le contrat, les widgets et les limites. Un module peut aussi vivre dans son propre dépôt, en Rust, JavaScript, TypeScript ou Python.

## Licence

[GPLv3 seulement](LICENSE). Les modules utilisent [wit-bindgen](https://github.com/bytecodealliance/wit-bindgen) (Apache-2.0 avec exception LLVM, Apache-2.0 ou MIT) et [serde_json](https://github.com/serde-rs/json) (MIT ou Apache-2.0) ; Trajets ajoute [jiff](https://github.com/BurntSushi/jiff) (Unlicense ou MIT) et interroge Google Maps ; [rspolib](https://github.com/mondeja/rspolib) lit leurs traductions à la compilation (MIT). La météo vient d'[Open-Meteo](https://open-meteo.com), CC BY 4.0.

`exemples/` s'appuie sur [jco et ComponentizeJS](https://github.com/bytecodealliance/jco) (JavaScript, TypeScript) et [componentize-py](https://github.com/bytecodealliance/componentize-py) (Python), Apache-2.0 avec exception LLVM ; un module compilé contient leur moteur. Les jours fériés viennent de [Canada Holidays](https://canada-holidays.ca), MIT.
