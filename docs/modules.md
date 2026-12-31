# Créer un module

Un module donne des outils à l'assistant et des widgets à l'écran. C'est un fichier `.wasm`, isolé : ni fichiers, ni variables d'environnement, un réseau limité aux adresses que la personne approuve, et une base de données à lui seul s'il la demande.

Tu l'écris dans le langage de ton choix, dans ton propre dossier ou dépôt : il suffit du programme `albertos`. Rust, JavaScript, TypeScript et Python ont chacun leur exemple.

Ce guide se suffit à lui-même : tu peux le donner à Claude avec ta demande.

- [Faire écrire un module par Claude](#faire-écrire-un-module-par-claude)
- [Démarrer](#démarrer)
- [Choisir un langage](#choisir-un-langage)
- [Dans ce dépôt](#dans-ce-dépôt)
- [L'API des modules](#lapi-des-modules)
- [La description](#la-description)
- [Les widgets](#les-widgets), avec les [icônes](icones.md)
- [Les notifications](#les-notifications)
- [Le réseau](#le-réseau)
- [Les médias](#les-médias)
- [La base de données](#la-base-de-données)
- [Les listes](#les-listes)
- [Boutons et actions sensibles](#boutons-et-actions-sensibles)
- [Écrire pour un modèle de langage](#écrire-pour-un-modèle-de-langage)
- [Essayer](#essayer)
- [Traduire](#traduire)
- [Installer](#installer)
- [Signature](#signature)
- [Limites](#limites)
- [Liste de contrôle](#liste-de-contrôle)

## Faire écrire un module par Claude

Crée ton projet comme dans [Démarrer](#démarrer), copie ce guide dedans sous le nom `modules.md` et ouvre Claude Code dans ce dossier. Remplis puis colle ceci :

```text
Transforme ce module d'exemple en module AlbertOS qui [ce qu'il doit faire].
Langage : [rust, javascript ou python]

Service : [nom et adresse, lien vers la documentation de son API]
Accès : [public, clé d'API, jeton ; ne me donne pas de vraie clé à écrire dans le code]
On doit pouvoir demander : « … », « … », « … »
Toujours affiché sur la page de repos : [quoi, ou rien]
Actions qui demandent un toucher à l'écran : [lesquelles, ou aucune]
Notifications : [ce qui mérite de prévenir, ou aucune]

Suis modules.md. Termine quand « albertos module FICHIER.wasm » réussit pour chaque
outil et que tu as regardé l'image des widgets en grand et en petit.
```

Dans le dépôt des modules d'AlbertOS, le skill `module-albertos` donne déjà ce guide à Claude.

Ne colle jamais un vrai jeton dans la conversation. Pour un essai réel, lance toi-même `albertos module` avec `--reglage`.

## Démarrer

Il faut le programme `albertos`, le même que celui qui ouvre l'interface. Pour l'obtenir, compile-le une fois depuis une copie du dépôt `AlbertOSCore`, puis range-le où tu veux :

```sh
cargo build --release -p albertos
install -D target/release/albertos ~/.local/bin/albertos
```

Il contient l'API et le banc d'essai : tu n'as plus besoin de ce dépôt-là ensuite.

Crée un projet, depuis une copie du dépôt `AlbertOSModules`, dans un dossier qui n'existe pas encore :

```sh
scripts/nouveau-projet.sh python ~/mon-module
```

Remplace `python` par `rust` ou `javascript` au besoin. Tu obtiens un module complet, qui donne les prochains jours fériés d'une province, et les commandes pour le compiler et l'essayer. Change ensuite l'outil, les réglages et la tuile. Le dossier peut devenir un dépôt Git tel quel.

**Quand AlbertOS évolue**, reprends l'API puis recompile. Un module fait pour une ancienne API peut être refusé :

```sh
albertos module contrat > wit/module.wit
```

## Choisir un langage

| Langage | Outil | Taille du `.wasm` | À savoir |
| --- | --- | --- | --- |
| Rust | `cargo`, cible `wasm32-wasip2` | 0,15 Mo | Le plus léger |
| JavaScript, TypeScript | `jco` et Node | 11 Mo | Le moteur JavaScript est dans le fichier |
| Python | `componentize-py` et Python 3 | 18 Mo | L'interpréteur est dans le fichier |

Tailles du même module d'exemple. Un fichier plus gros est plus long à compiler sur l'appareil, à chaque démarrage et à l'installation.

Le reste de ce guide montre du Rust. Voici ce qui change ailleurs :

| | Rust | JavaScript | Python |
| --- | --- | --- | --- |
| Fonctions fournies | `bindings::albertos::module::http::request(…)` | `import { request } from "albertos:module/http@1.0.0-beta.4"` | `from wit.imports.albertos.module_v1_0_0_beta_4 import http` |
| Fonctions à écrire | `impl Guest` | `export function onAction(id)` | Classe marquée `@guest` |
| Rendre une erreur | `Err("…".to_owned())` | `throw "…"`, un texte et non un `Error` | `raise Err("…")` |
| Lire l'erreur de l'hôte | `Err(message)` | `catch (error)`, dans `error.payload` | `except Err as error`, dans `error.value` |
| Champ absent (`option`) | `None` | `undefined` | `None` |
| Réponse d'un outil | `Reply { summary, widgets, images }` | `{ summary, widgets, images }` | `Reply(summary, widgets, images)` |

### Rust

```sh
rustup target add wasm32-wasip2
cargo build --release --target wasm32-wasip2
albertos module target/wasm32-wasip2/release/jours_feries.wasm next_holidays
```

### JavaScript

```sh
npm install
npm run build
albertos module jours-feries.wasm next_holidays
```

- **Ni `fetch` ni modules de Node** : le réseau passe par `httpRequest`, qui rend directement la réponse, sans `await`.
- **`--disable all`** dans `package.json` retire l'heure et le hasard. Pour `new Date()` ou `Math.random()`, remplace-le par `--disable http fetch-event`.
- **Une bibliothèque npm**, ou plusieurs fichiers : ajoute `--bundle` à la commande.
- **TypeScript** : nomme le fichier `module.ts` dans la même commande, rien d'autre ne change.

### Python

```sh
python3 -m venv .venv
.venv/bin/pip install -r requirements.txt
.venv/bin/componentize-py -d wit/module.wit -w module componentize --stub-wasi module -o jours-feries.wasm
albertos module jours-feries.wasm next_holidays
```

- **Ni `requests` ni `urllib`** : le réseau passe par `http.request`.
- **`--stub-wasi`** retire l'heure et le hasard. Pour `datetime.now()` ou `random`, enlève-le.
- **Une bibliothèque** écrite tout en Python marche si tu donnes son dossier : `-p . -p .venv/lib/python3.X/site-packages`, avant le nom du module.
- **Pour l'aide de l'éditeur**, `componentize-py -d wit/module.wit -w module bindings liaisons` écrit les types.

### Un autre langage

Tout outil qui produit un **composant** WebAssembly (et non un simple module) à partir de `wit/module.wit` convient : C, C++, C#, Go avec TinyGo, MoonBit. Trois règles :

- Le composant cible le monde `module` de l'API et écrit toutes ses fonctions `export`.
- En dehors de l'API, il ne demande que WASI 0.2. L'heure et le hasard répondent ; fichiers, variables et réseau de WASI sont vides ou refusés, et `wasi:http` manque.
- `describe` tient dans 64 Mo de mémoire, moteur du langage compris.

`albertos module fichier.wasm` dit tout de suite si le résultat convient.

## Dans ce dépôt

Les modules d'AlbertOS sont dans `modules/`. **Chaque dossier est un projet à part**, dans le langage qu'il veut : ses dépendances et son verrou ne regardent que lui. Il doit seulement avoir :

| Fichier | Rôle |
| --- | --- |
| `compiler.sh FICHIER.wasm` | Compile le module et écrit ce fichier |
| `verifier.sh` | Contrôle et essaie le module seul |
| `wit/module.wit` | L'API qu'il suit : un lien vers sa version dans `wit/versions/`, à la racine |
| `nouveautes.json` | Ce que change chaque version, en cinq langues |
| `README.md`, `README.en.md`, `.es`, `.it`, `.pt` | Son mode d'emploi, où mène le magasin |
| `Cargo.toml`, `package.json`, `module.js` ou `module.py` | Son numéro de version ; pour un autre langage, ajoute l'endroit à `ENDROITS`, dans `scripts/version.py` |

Pour en ajouter un, avec un nom en minuscules, chiffres et tirets, 21 au plus. Le langage est Rust, sauf si tu en nommes un autre :

```sh
scripts/nouveau-module.sh horaires "Horaires de bus"
scripts/nouveau-module.sh marees "Marées" python
scripts/essayer-module.sh horaires greet '{"name":"Léa"}'
```

Le dernier compile puis lance `albertos module`, avec les mêmes options. Il lui faut le dépôt `AlbertOSCore` à côté de celui-ci, ou le programme `albertos` installé. Deux exemples complets : [`modules/meteo`](../modules/meteo/src/lib.rs) (HTTP, graphiques, tableau) et [`modules/home-assistant`](../modules/home-assistant/src/lib.rs) (WebSocket, jeton, confirmations). Dans le dépôt `AlbertOSCore`, `crates/test/examples/demo` montre tous les widgets.

Avant de livrer :

```sh
scripts/verifier.sh
```

`scripts/build-modules.sh` les compile dans `modules/dist/`, tous ou ceux que tu nommes. L'image d'AlbertOS n'en contient aucun : on les installe depuis la page d'administration.

**Versions et nouveautés :** chaque module a son numéro, et ses nouveautés dans `modules/NOM/nouveautes.json`, en cinq langues. `scripts/version.py horaires 0.2.0` change le numéro et refait `CHANGELOG.md`. `scripts/preparer.py horaires` le prépare pour le magasin du site, dans `modules/dist/prets` ; il refuse un module changé sans nouvelle version. Avec la clé des modules sur la machine, il signe aussi la fiche. Un module qui déclare `media` y porte l'étiquette « Média ». La règle des numéros est dans [AGENTS.md](../AGENTS.md).

## L'API des modules

Elle est dans `wit/module.wit`, écrite par `albertos module contrat`, et porte un numéro : c'est la **v1.beta4** (`1.0.0-beta.4`). Le module n'a rien à déclarer : son API est inscrite dans le fichier compilé.

**Tant que l'API est en bêta, un module ne marche qu'avec la bêta pour laquelle il est compilé.** Quand elle change, reprends `wit/module.wit`, recompile et publie une nouvelle version. AlbertOS montre l'API de chaque module, dans le magasin et dans **Réglages > Installés**, à l'écran et dans l'administration. Il refuse celle qu'il ne lit pas et dit quoi mettre à jour : le module ou l'appareil.

Le module reste chargé et garde sa mémoire ; il ne reçoit qu'un appel à la fois.

À écrire, dans l'interface `guest` :

| Fonction | Quand | Rend |
| --- | --- | --- |
| `describe()` | Avant toute approbation, sans réseau | La description, en JSON |
| `configure(config)` | Au démarrage, et à chaque changement de réglage | Une erreur si un réglage est inutilisable |
| `call(tool, args)` | L'assistant utilise un outil | `summary` pour le modèle, `widgets` pour l'écran |
| `refresh()` | Au démarrage, dès qu'une de ses adresses est joignable ou après 15 secondes, puis toutes les `refresh_seconds` | La tuile de la page de repos, ou un texte vide |
| `on_action(id)` | Quelqu'un touche un bouton du module | Une erreur, montrée à l'écran |
| `on_message(socket, message)` | Un WebSocket reçoit un message | Vrai pour rafraîchir la tuile |
| `on_close(socket)` | Un WebSocket se ferme | Rien |
| `on_response(demande, réponse)` | La réponse d'un `http.start` arrive | Vrai pour rafraîchir la tuile |
| `on_permission(nom, accordée)` | La personne accorde, refuse ou retire une permission, ou change la position de la maison | Vrai pour rafraîchir la tuile |
| `on_credential(besoin, identifiant)` | La personne répond à `credentials.request`, ou supprime l'identifiant | Vrai pour rafraîchir la tuile |
| `on_task(tâche, issue, réponse)` | Une tâche que tu as lancée est finie | Vrai pour rafraîchir la tuile |
| `run(nom, args)` | Le travail d'une tâche, dans un second exemplaire du module | Sa réponse, donnée à `on_task` |

Fournies, une interface par capacité :

| Fonction | Effet |
| --- | --- |
| `http.request(méthode, url, en-têtes, corps)` | Rend le corps, en texte. Un statut hors 2xx est une erreur qui commence par `HTTP 404` |
| `http.fetch(méthode, url, en-têtes, corps)` | La même chose en octets, pour une image ou un fichier. Rend le statut, les en-têtes et le corps |
| `http.start(méthode, url, en-têtes, corps)` | Comme `fetch`, sans attendre : rend un numéro, et la réponse arrive par `on_response` |
| `websocket.connect(url)` | Ouvre un WebSocket et rend son numéro |
| `websocket.send(socket, message)` | Envoie un texte |
| `notifications.notify(canal, id, titre, texte)` | Envoie une notification, voir plus bas |
| `notifications.post(notification)` | La même chose, avec une image et des boutons |
| `notifications.withdraw(canal, id)` | La retire |
| `media.snapshot(source, largeur)` | Prend une image JPEG d'une caméra ou d'une vidéo, voir [les médias](#les-médias) |
| `media.probe(source)` | Dit ce que contient un flux |
| `media.open(source, textes)` | Ouvre un son, une photo ou une vidéo dans la page Média |
| `database.execute(sql, valeurs)` | Exécute une instruction dans la base du module, voir plus bas |
| `database.batch(instructions)` | Les exécute toutes, ou aucune |
| `files.write(nom, octets)`, `read`, `delete`, `list` | Garde des fichiers dans le dossier du module, 16 Mo au plus chacun |
| `location.current()` | Rend la position de la maison, au niveau que la personne accorde : l'adresse, la ville, ou à dix kilomètres près |
| `tasks.start(nom, args, titre)`, `stop`, `progress` | Travaille plusieurs minutes, voir [les tâches longues](#les-tâches-longues) |
| `credentials.marker(identifiant, partie, forme)` | Rend une marque à placer dans une requête, voir [les secrets](#les-secrets) |
| `credentials.digest(…)` | La même chose, avec une empreinte du secret |
| `credentials.request(besoin)`, `granted`, `release` | Demande un identifiant à la personne, voir [les secrets](#les-secrets) |
| `context.permission(nom)` | Dit si une permission est accordée, refusée ou pas encore décidée, sans la demander |
| `context.supports(nom)` | Vrai si l'appareil connaît cette interface ou cette sorte de widget |
| `log.write(message)` | Écrit dans le journal de l'appareil |

Règles à connaître :

- **`configure` ne va pas sur le réseau.** Il peut être absent au démarrage : garde les réglages et connecte-toi au premier besoin, dans `call` ou `refresh`.
- **`refresh` répare.** C'est le moment de rouvrir une connexion perdue. S'il rend une erreur, il est rappelé après 2 s, puis 4, 8, jusqu'à une minute, sans dépasser `refresh_seconds`.
- **Une erreur est une phrase**, dans la langue de l'appareil, sans majuscule ni point : le modèle la lit et l'explique. `Err("ville introuvable : Montréa".to_owned())`.
- **Un module qui panique, boucle ou dépasse sa mémoire est relancé à neuf.** Une information à garder va dans [sa base](#la-base-de-données).
- **Mémoire partagée :** le module n'a qu'un fil. `thread_local!` avec `RefCell` suffit.

## La description

`describe` rend cet objet. `id` et `name` sont à donner.

```json
{
  "id": "exemple.horaires-bus",
  "name": "Horaires de bus",
  "version": "1.0.0",
  "description": "Prochains passages à ton arrêt.",
  "permissions": [
    { "name": "http", "why": "Lire les horaires", "hosts": ["api.exemple.ca"] },
    { "name": "database", "why": "Garder tes arrêts" },
    { "name": "location", "why": "Trouver l'arrêt le plus proche", "optional": true, "level": "exact" }
  ],
  "settings": [
    { "key": "stop", "label": "Numéro d'arrêt", "default": "" },
    { "key": "token", "label": "Clé d'API", "kind": "secret" },
    { "key": "units", "label": "Affichage", "kind": "choice", "default": "relative",
      "options": [
        { "value": "relative", "label": "Dans 5 minutes" },
        { "value": "clock", "label": "À 14 h 05" }
      ] }
  ],
  "refresh_seconds": 60,
  "tools": [{
    "name": "next_buses",
    "title": "Prochains bus",
    "description": "Donne les prochains passages. Sans arrêt, utilise celui de la maison.",
    "mode": "free",
    "parameters": {
      "type": "object",
      "properties": {
        "stop": { "type": "string", "description": "Numéro d'arrêt, seulement si la personne en donne un" }
      }
    }
  }]
}
```

**`id`** : `auteur.module`, en minuscules sans accent, chiffres et tirets, 30 signes au plus. Choisis ton propre nom d'auteur ; `albertos` est réservé aux modules de ce dépôt. **Ne le change jamais :** c'est à lui qu'AlbertOS reconnaît une nouvelle version, et le module y perdrait ses réglages et ses jetons. AlbertOS lit ce champ depuis la 0.9.0.

**`permissions`** : tout ce que le module peut faire hors de sa mémoire. Voir [les permissions](#les-permissions).

**`theme`** : `true` pour recevoir les couleurs de l'écran, utiles seulement à un module qui dessine des images. `configure` reçoit alors un objet de plus, et le module est relancé quand la personne change de thème :

```json
"theme": { "dark": true, "canvas": "#0a1018", "surface": "#141d2a", "line": "#2b3a4f",
           "text": "#e9eef5", "muted": "#a3b0c2", "accent": "#63a8ff" }
```

`surface` est le fond d'un widget, `canvas` celui de l'écran. Un AlbertOS d'avant la 0.14.0 ne l'envoie pas : prévois des couleurs par défaut, comme dans `modules/meteo/src/radar.rs`.

**`zone`** : `true` pour recevoir le fuseau horaire de l'appareil dans `configure`, comme `"zone": "America/Toronto"`. Sinon, le module n'a que l'heure universelle. Il est relancé quand le fuseau change.

**`scope`** : à qui sert le module, `["house"]` par défaut. Voir [les profils](#les-profils).

**`settings`** : `configure` les reçoit dans un objet JSON, tous en texte, avec `language` en plus, et `theme` si le module le demande.

| `kind` | Champ affiché | Valeur reçue |
| --- | --- | --- |
| `text` (par défaut) | Texte | Le texte |
| `secret` | Masqué, jamais réaffiché | Un identifiant, jamais le secret, ou un texte vide. Voir [les secrets](#les-secrets) |
| `url` | Adresse | L'adresse. L'enregistrer permet aussi son hôte, pour les moyens de `"for"` ; `"ports": "all"` permet tous les ports de cet appareil. `"find"` y ajoute une [recherche](#chercher-un-appareil) |
| `email` | Adresse de courriel | Le texte |
| `number` | Nombre entier et positif ; `"decimal": true` permet la virgule, `"negative": true` le signe | Le nombre, avec un point : `-1.5` |
| `time` | Heure | `08:45`, toujours sur 24 heures |
| `date` | Calendrier | `2027-01-14` |
| `choice` | Liste, d'après `options` | Le `value` choisi |
| `toggle` | Interrupteur | `yes` ou `no` |

`email`, `number`, `time` et `date` choisissent le clavier de l'écran. Ils demandent AlbertOS 0.17.0-beta.2 dans un réglage : une version plus ancienne refuse le module. Un champ peut rester vide. Vérifie quand même la valeur.

Ajoute `"hint"` pour expliquer un réglage sous son champ, surtout ce qui se passe s'il reste vide, et `"tool": "next_buses"` pour le ranger sous un outil.

### Chercher un appareil

`"find"`, sur un réglage ou un champ de liste de genre `url`, ajoute un bouton « Rechercher » : `"_home-assistant._tcp"` pour un service annoncé en mDNS, ou `"onvif"` pour les caméras. AlbertOS cherche lui-même, seulement quand la personne touche le bouton, et ton module ne reçoit que l'adresse choisie : `http://192.168.1.20:8123`, ou l'adresse ONVIF complète d'une caméra. Elle reste facile à taper à la main : garde un exemple ou un `hint`. Une version d'AlbertOS qui ne connaît pas `find` l'ignore.

**`tools`** : `name` a des lettres sans accent, chiffres, `_` et `-`, 30 au plus. `parameters` est un schéma JSON. `mode` est proposé, la personne peut le changer :

| `mode` | L'assistant utilise l'outil |
| --- | --- |
| `free` | Librement (par défaut) |
| `ask` | Après un toucher à l'écran |
| `off` | Jamais |

**`acts`** : mets `true` pour un outil qui fait quelque chose, au lieu de renseigner : un son bref dit alors que c'est réussi. Rien ne sonne si la réponse a un bouton `cancel`, puisque l'action attend encore un accord.

**`refresh_seconds`** : 300 par défaut, 10 au moins. Choisis la plus longue période acceptable.

## Les permissions

| `name` | Permet | Interface |
| --- | --- | --- |
| `http` | Joindre les adresses de `hosts` | `http` |
| `websocket` | Y garder une connexion ouverte | `websocket` |
| `media` | En prendre une image, en jouer ou en proposer un média | `media` |
| `notifications` | Prévenir la personne | `notifications` |
| `database` | Une base SQLite | `database` |
| `files` | Un dossier | `files` |
| `location` | La position de la maison ; `"level"` vaut `"exact"` (l'adresse), `"city"` (la ville), ou rien (à dix kilomètres près) | `location` |
| `credentials` | Demander un compte ou une clé que garde AlbertOS | `credentials` |
| `background` | Travailler plusieurs minutes, sans bloquer le module | `tasks` |

- **Une permission s'accorde avec le module, ou plus tard.** Sans `optional`, elle s'accorde avec lui, et la refuser l'arrête. Avec `"optional": true`, AlbertOS la demande à l'écran la première fois que tu t'en sers, et l'appel échoue d'ici là. `on_permission` te dit la réponse.
- **La personne change d'avis à tout moment**, dans **Applications > Permissions**, sans relancer le module. Un refus est une réponse normale : continue sans.
- **`why`** est lu par la personne : dis à quoi sert la permission, pas ce qu'elle est.
- **Demande le moins possible.** Se servir d'une interface sans demander sa permission fait échouer l'appel.
- **Ne redemande pas ce que l'appareil sait déjà :** la ville, l'adresse, le pays, le fuseau horaire, la langue ou le thème. Prends-les dans `location`, `zone`, `language` et `theme`, plutôt que d'en faire un réglage.
- **La position peut être incomplète :** écrite à la main, elle peut n'avoir que l'adresse. La ville et le pays sont alors vides, et la latitude et la longitude valent zéro.
- **La position peut manquer** (`unknown`) ou être moins précise que demandé : regarde `level`. L'adresse est vide sans `exact`, le nom de la ville aussi sans `city`.

**`hosts`** accompagne `http`, `websocket` et `media` : `hôte` ou `hôte:port`, sans `https://` ni chemin. Pour une raison propre à une adresse, écris `{ "host": "api.exemple.ca", "why": "Lire les horaires" }`. Une permission sans `hosts` suffit si les adresses viennent d'un réglage ou d'une liste `url`.

```json
"permissions": [
  { "name": "http", "why": "Chercher des stations", "hosts": ["api.exemple.ca"] },
  { "name": "media", "why": "Jouer la station choisie", "hosts": ["https://*"] }
]
```

| Adresse | Permet | L'écran avertit |
| --- | --- | --- |
| `api.exemple.ca`, `serveur:8123` | Un hôte et un port | Non |
| `192.168.1.49:*` | Tous les ports de cet appareil | Oui |
| `https://*`, `http://*` | Toute adresse d'Internet, chiffrée ou non ; jamais celles de la maison | Oui |

N'en demande pas plus qu'il ne faut : `*:*` et `192.168.1.*` n'existent pas.

## Les profils

La maison peut avoir plusieurs personnes, chacune avec son profil et son NIP. `scope` dit à qui sert ton module :

| `scope` | Exemplaires | Pour |
| --- | --- | --- |
| `["house"]` (par défaut) | Un seul, pour tous | La météo, les lampes |
| `["user"]` | Un par personne qui l'active | Un agenda, un courriel |
| `["house", "user"]` | Celui de la maison, et un pour qui veut le sien | Une liste de courses |

- **Un exemplaire est un module entier :** sa mémoire, sa base, ses fichiers, ses réglages, ses permissions et ses identifiants. Tu n'as rien à trier, et rien ne passe de l'un à l'autre.
- **`context.serves()`** dit si cet exemplaire sert à la maison ou à une personne, jamais à laquelle.
- **Ses notifications suivent son profil :** sans lui, l'écran dit seulement « Pour Léa ».
- **Sans profil ouvert,** seul sert un module de la maison qu'un administrateur a permis à tous. Mets `"private": true` sur un outil qui ne devrait pas l'être, comme ouvrir une porte : il reste fermé jusqu'à ce que l'administrateur en décide autrement. `"private": true` à la racine le déconseille pour tout le module.

[`modules/agenda`](../modules/agenda/src/lib.rs) est un exemple de portée `user`.

## Les secrets

Un module ne voit jamais un mot de passe, une clé ou un jeton saisi par la personne. Il reçoit un identifiant, en fait une **marque**, et place cette marque dans sa requête. AlbertOS met le secret à la place au moment d'envoyer, et seulement vers les adresses liées à ce secret.

```rust
use bindings::albertos::module::credentials::{self, Form, Part};

// `key` vient de `configure` : c'est l'identifiant du réglage `secret`.
let token = credentials::marker(&key, Part::Secret, Form::Plain).map_err(|error| format!("{error:?}"))?;
let headers = [("Authorization".to_owned(), format!("Bearer {token}"))];
let body = http::request("GET", "https://api.exemple.ca/stops/52618", &headers, None)?;
```

| `form` | Où placer la marque |
| --- | --- |
| `plain` | Dans un en-tête |
| `url` | Dans une adresse : paramètre, chemin, ou mot de passe d'un `rtsp://` ; jamais dans l'hôte |
| `json` | Entre guillemets, dans un corps ou un message WebSocket |
| `xml` | Entre deux balises |
| `basic` | Après `Basic `, avec le compte |

- **`digest`** place une empreinte de `before`, du secret et d'`after`, pour un service qui ne veut pas du secret lui-même, comme ONVIF. Pour un `hmac`, le secret est la clé. Tu ne vois pas l'empreinte : elle suffirait à retrouver un mot de passe trop simple.
- **Un réglage `secret` sert vers les adresses du module**, un champ `secret` d'une liste vers celles de son élément. Ils ne demandent pas la permission `credentials`.
- **Une marque ne se garde pas :** refais-la à chaque requête. Garde l'identifiant, vide si la personne n'a rien saisi.
- **Une marque envoyée ailleurs fait échouer la requête.** Un secret que le serveur répète est retiré de sa réponse.
- **Un jeton que ton module reçoit d'un service** n'est pas protégé ainsi : ne l'écris jamais avec `log`.

**Un compte partagé entre modules** se demande avec `credentials.request`, et la permission `credentials`. La personne choisit un compte déjà enregistré ou en saisit un, dans **Applications > Comptes** :

```rust
let need = Need {
    name: "calendar".to_owned(), kind: Kind::Login, service: "Nextcloud".to_owned(),
    hosts: vec!["nuage.exemple.ca".to_owned()], scopes: vec![], why: "Lire ton agenda".to_owned(),
};
match credentials::request(&need) {
    Ok(id) => { /* prêt : `marker` accepte `id` */ }
    Err(credentials::Error::Pending) => { /* `on_credential("calendar", …)` donnera la réponse */ }
    Err(error) => return Err(format!("{error:?}")),
}
```

Nomme des adresses précises, permises au module. Redemander le même `name` rend le même identifiant ; une adresse de plus demande un nouvel accord. Hors d'un geste de la personne, une demande ne s'affiche qu'une fois. 

**Un compte en ligne** se demande de la même façon, avec `Kind::Account`. `service` vaut `microsoft`, ou le nom du serveur `OpenID Connect` que la personne a réglé, et `scopes` nomme les droits voulus, comme `Mail.Read` ; n'y mets ni `openid` ni `offline_access`. `marker` place alors un jeton d'accès limité à ces droits, qu'AlbertOS renouvelle : refais la marque à chaque requête, et une fois de plus après un `HTTP 401`. `expired` veut dire que la personne doit se reconnecter ; elle est déjà prévenue. Un jeton de Microsoft ne part que vers `graph.microsoft.com`, `outlook.office.com` et `outlook.office365.com`.

## Traduire

La personne choisit la langue de l'appareil : français, anglais, espagnol, italien ou portugais. Un module en une seule langue marche aussi ; le traduire est facultatif.

**Dans `describe`**, tout texte montré à la personne peut être un objet, un texte par langue :

```json
{ "key": "stop", "label": { "fr": "Arrêt", "en": "Stop" }, "default": "12" }
```

L'hôte garde la langue de l'appareil, sinon le français, sinon l'anglais. `describe` est appelé une seule fois, avant de connaître la langue : donne-les toutes. Traduis aussi les descriptions d'outils et de paramètres : le modèle les lit, et la page d'administration montre celles des outils.

**Dans le reste du module**, `configure` reçoit un code dans `language` : `fr`, `en`, `es`, `it`, `pt`, ou une autre langue choisie pour la voix, à traiter comme le français. Le module est relancé quand elle change. Garde-la, et range les textes dans une table dont le français est la clé :

```rust
const LANGUAGES: [&str; 4] = ["en", "es", "it", "pt"];
const TEXTS: [(&str, [&str; 4]); 1] = [("Ville", ["City", "Ciudad", "Città", "Cidade"])];
```

Deux petites fonctions suffisent, comme dans les trois modules d'exemple : `tr("Ville")` donne le texte dans la langue de l'appareil, ou le français, et `all("Ville")` donne l'objet de toutes les langues pour `describe` (`all_languages` en Python).

- **À traduire :** `summary`, widgets, boutons, erreurs, notifications et `log`.
- **À ne jamais traduire :** `id`, `key`, `value`, noms d'outils et de canaux. Donne un `id` à chaque widget de `refresh`, sinon la personne perd ses choix en changeant de langue.
- **Une phrase entière par texte.** L'ordre des mots change d'une langue à l'autre.
- **Nombres et dates :** « 21,5 » et « 14 h » en français, « 21.5 » et « 14:00 » en anglais. L'ordre d'une date change aussi : « jeudi 24 juin », « Thursday, June 24 », « jueves, 24 de junio ».

`albertos module fichier.wasm --langue en` essaie une langue. Les trois modules d'exemple parlent les cinq langues. Un service, lui, n'en connaît parfois que deux : le leur donne les noms des jours fériés en français et en anglais, et les autres langues montrent l'anglais.

**Dans ce dépôt**, les textes d'un module sont plutôt dans le dossier `lang/` du module, un fichier `.po` par langue, comme `modules/meteo/lang/en.po`. Avec le `build.rs` de `modules/meteo` et `rspolib` dans `[build-dependencies]`, le module reçoit `all("Ville")` pour `describe`, `speak(code)` pour `configure` et `tr("Ville")` partout ailleurs, comme dans `modules/meteo`. Ajoute son nom au test `les_textes_des_modules_sont_traduits`.

## Les widgets

`widgets` et `refresh` rendent un tableau JSON, en texte. Un texte vide veut dire aucun widget.

| `type` | Champs | Facultatifs |
| --- | --- | --- |
| `kpi` | `title`, `value` (texte) | `unit`, `detail`, `tone` |
| `chart` | `title`, `labels`, `values` (nombres) | `unit`, `kind` : `line` ou `bar` |
| `table` | `title`, `columns`, `rows` | |
| `timeline` | `title`, `items` de `time`, `label` | `detail` par élément |
| `text` | `body` | `title` |
| `actions` | `actions` de `id`, `label` | `title`, `tone` par bouton |
| `controls` | `groups`, voir plus bas | `title` |
| `image` | `alt`, `data` (PNG ou JPEG en base64) | `title` |

Tout widget accepte aussi un **`id`**. La personne peut masquer chaque widget de la page de repos, le déplacer ou le ranger sur une autre page ; un widget nouveau arrive sur la première. Son choix est noté sous cet `id`, ou sous le titre s'il n'y en a pas. Donne un `id` fixe à chaque widget de `refresh`, pour qu'un titre qui change, ou une autre langue, ne fasse pas oublier ce choix.

`tone` vaut `neutral`, `good`, `warning` ou `danger`.

```json
[
  { "type": "kpi", "title": "Ligne 80", "value": "5", "unit": "min", "detail": "Direction nord", "tone": "good" },
  { "type": "table", "title": "Ensuite", "columns": ["Ligne", "Passage"], "rows": [["80", "14 h 12"], ["435", "14 h 20"]] },
  { "type": "actions", "title": "Rappel", "actions": [{ "id": "remind:80", "label": "Me prévenir" }] }
]
```

- Autant de `labels` que de `values`, et autant de cellules que de `columns` : sinon tout est refusé.
- Les valeurs sont du texte prêt à lire : `"21,5"` et non `21.5`.
- Donne un titre stable à chaque widget de la tuile : la personne le masque et le déplace d'après ce titre.
- Pense au plus petit écran : une colonne y fait 236 px. Deux colonnes par tableau, titres courts.

### Commandes : boutons à icône et curseurs

`controls` réunit des appareils, par exemple ceux d'une pièce. Chaque élément de `groups` en est un, et tous ses champs sont facultatifs :

| Champ | Effet |
| --- | --- |
| `title`, `detail` | Nom, puis état ou précision en plus petit |
| `icon` | Icône qui montre l'état |
| `on`, `tint` | Actif : l'icône prend sa couleur |
| `value`, `unit` | Mesure en grand, déjà mise en forme : `"21,5"` |
| `level` | Barre de 0 à 100, pour une batterie ou un volet |
| `buttons` | Boutons de `id`, `icon`, `label`, avec `on` et `tint` au besoin. Un seul se range à côté du nom ; plusieurs forment un bloc sur une ligne, 8 au plus, sous le curseur si le groupe n'a pas de nom |
| `sliders` | Curseurs de `id`, `label`, `value`, avec au besoin `min` (0), `max` (100), `step` (1), `unit`, `icon`, `on`, `tint`, et `toggle` : l'`id` envoyé quand on touche l'icône. Couleurs et boutons `tab` : voir plus bas |

```json
{ "type": "controls", "title": "Salon", "groups": [
  { "title": "Température", "icon": "thermometer", "value": "21,5", "unit": "°C" },
  { "sliders": [{ "id": "dim:plafond", "label": "Plafonnier", "value": 60, "step": 5, "unit": "%",
                  "icon": "lightbulb", "toggle": "tap:plafond", "on": true, "tint": "light" }] },
  { "title": "Musique", "detail": "Gymnopédie nº 1", "icon": "speaker", "on": true,
    "buttons": [
      { "id": "previous", "icon": "skip-back", "label": "Précédent" },
      { "id": "pause", "icon": "pause", "label": "Mettre en pause", "on": true },
      { "id": "mute", "icon": "volume-x", "label": "Couper le son" }] }
] }
```

- **Un curseur envoie `id=valeur`** à `on_action` quand le doigt se lève : `dim:plafond=45`. La valeur est toujours entre `min` et `max`, et suit `step`.
- **Rends la tuile à jour après l'action.** L'écran montre la nouvelle valeur en attendant, puis la tienne.
- **Des couleurs :** `colors`, de 2 à 16 couleurs `#rrggbb`, peint la barre de `min` à `max` : un arc-en-ciel, du froid au chaud, du vert au rouge. Sans `unit`, la valeur n'est pas écrite. `color` donne à l'icône allumée une couleur exacte, à la place de `tint`.
- **Plusieurs réglages, une seule place :** donne à chaque curseur du groupe un `tab`, avec `icon` et `label`. Un seul curseur se montre, le premier d'abord, et une ligne de boutons amène les autres. S'il manque un seul `tab`, tous se montrent.
- **`icon`** est un nom de Lucide : [liste complète](icones.md). Choisis celle de l'état actuel, `lightbulb` ou `lightbulb-off`, et dis dans `label` ce que fera le bouton.
- **`tint`** a un sens, le même partout : `accent` (actif, par défaut), `light` (lumière), `heat` (chaleur), `cool` (froid, eau), `good` (en ordre), `warning` (à surveiller), `danger` (problème). L'icône et `detail` doivent suffire à qui ne voit pas la couleur.

Une lampe dont on règle l'intensité, puis la couleur :

```json
{ "type": "controls", "title": "Bureau", "groups": [
  { "sliders": [
      { "id": "dim:bureau", "label": "Bureau", "value": 80, "unit": "%",
        "icon": "lightbulb", "toggle": "tap:bureau", "on": true, "color": "#ff8000",
        "tab": { "icon": "sun", "label": "Intensité" } },
      { "id": "hue:bureau", "label": "Bureau", "value": 30, "max": 360,
        "icon": "lightbulb", "toggle": "tap:bureau", "on": true, "color": "#ff8000",
        "colors": ["#ff0000", "#ffff00", "#00ff00", "#00ffff", "#0000ff", "#ff00ff", "#ff0000"],
        "tab": { "icon": "palette", "label": "Couleur" } }] }
] }
```

## Les notifications

Un module prévient la personne sans qu'elle demande rien : rendez-vous qui approche, courriel reçu, colis livré. Déclare d'abord tes **canaux** dans `describe`, un par sorte de notification, 12 au plus :

```json
{
  "name": "Agenda",
  "channels": [
    { "name": "soon", "title": "Rendez-vous proches", "description": "Trente minutes avant chaque rendez-vous." },
    { "name": "invites", "title": "Invitations", "description": "Quand quelqu'un t'invite.",
      "prompt": "Dis-moi qui invite, quand, et si cela tombe en même temps qu'autre chose." },
    { "name": "changes", "title": "Changements", "description": "Heure ou lieu modifié.", "mode": "silent" }
  ]
}
```

La personne choisit ce que devient chaque canal, à l'écran ou dans l'administration :

| Choix | Effet |
| --- | --- |
| Afficher et sonner (`show`, par défaut) | Bannière, son, lecture à voix haute, puis gardée dans le volet |
| Garder en silence (`silent`) | Dans le volet seulement |
| Analyser avec l'assistant | Le modèle lit la notification avec la consigne de la personne, et n'affiche que ce qui mérite son attention |
| Ne rien montrer (`off`) | Ignorée |

`mode` propose `show`, `silent` ou `off`. L'analyse coûte des appels au modèle : seule la personne peut la choisir. `prompt` propose sa consigne.

Envoie ensuite, d'où tu veux sauf `describe`. `post` ajoute une `image` JPEG ou PNG, de 1 Mo au plus, et jusqu'à trois `buttons` ; un toucher arrive dans `on_action`, avec l'`id` du bouton.

```rust
notifications::notify("soon", &event.id, "Dentiste dans 30 minutes", "Pars à 9 h 05.")?;
notifications::withdraw("soon", &event.id)?; // rendez-vous annulé
```

- **`id` désigne la chose signalée**, pas l'envoi : l'identifiant du rendez-vous ou du message. Le même `id` avec un autre texte met la notification à jour, sans sonner de nouveau.
- **Renvoyer la même ne fait rien**, même si la personne l'a écartée, même après un redémarrage. Tu peux donc parcourir tes rendez-vous à chaque `refresh` et tout renvoyer, sans rien retenir.
- **Pas d'heure relative qui change** dans le titre ou le texte : « dans 12 minutes » recalculé à chaque passage serait un nouveau texte. Écris « à 9 h 30 », ou fixe la phrase au premier envoi.
- **Titre court et complet**, texte qui se suffit : il est lu à voix haute, et c'est tout ce que l'analyse connaît.
- **Le texte est tenu pour étranger.** AlbertOS le donne au modèle comme une donnée, sans outils sauf si la personne le permet. N'y mets pas de consigne pour le modèle.
- **Limites :** 60 notifications par heure, 12 analyses par heure, 20 affichées à la fois par module.

## Le réseau

```rust
let body = http::request("GET", "https://api.exemple.ca/stops/52618", &[], None)?;
```

- Une clé ou un mot de passe s'ajoute par une [marque](#les-secrets).
- Seuls répondent les hôtes de `hosts` que la personne a approuvés, ceux qu'elle a ajoutés et l'hôte d'un réglage `url` enregistré.
- Les redirections ne sont pas suivies : donne l'adresse finale.
- Encode ce que tu mets dans une adresse (voir `encode` dans `modules/meteo`).
- Pour une image, `http::fetch` donne ses octets : mets-les en base64 dans `data` d'un widget `image`. Tout statut est une réponse : vérifie `status` avant de lire `body`. Une réponse peut faire 16 Mo, une valeur de la base 1 Mo.
- Garde en mémoire ce qui change peu, plutôt que de redemander à chaque appel.

**Attendre sans bloquer.** Un module ne reçoit qu'un appel à la fois : attendre dix secondes un serveur l'empêche de répondre. `http::start` rend tout de suite un numéro, et la réponse arrive dans `on_response`. Elle dure 60 s au plus, et quatre peuvent courir à la fois. C'est ce qu'il faut pour un serveur qui répond quand il a du nouveau.

## Les médias

Le module demande, AlbertOS fait : `ffmpeg` tourne à part, et ne joint que les hôtes permis pour `media`. Le module ne reçoit jamais de son ni de vidéo.

- **Une image informe et se renouvelle**, comme une caméra ou une carte : mets-la dans un widget `image`, avec `snapshot`. Elle prend une à quelques secondes.
- **Une photo, un son ou une vidéo se regarde ou s'écoute :** ouvre-le dans la page Média, avec `open`.

```rust
let password = credentials::marker(&key, Part::Secret, Form::Url).map_err(|error| format!("{error:?}"))?;
let source = Origin { url: format!("rtsp://moi:{password}@192.168.1.49:554/stream1"), headers: vec![] };
let image = media::snapshot(&source, 960)?;
let id = media::open(&source, &About { title: "Cour".to_owned(), subtitle: String::new(), cover: None, live: true })?;
```

- **`open` demande `"media": { "open": true }`** dans `describe`, et ne marche que si la personne le demande : pendant un outil ou `on_action`. Depuis `refresh`, `on_response` ou une tâche en arrière-plan, il est refusé.
- **AlbertOS reconnaît la sorte** de média. `live` dit qu'un flux n'a pas de fin : il se rouvre seul après une panne.
- **Un compte et un mot de passe** vont dans l'adresse : le compte encodé (`@` devient `%40`), le mot de passe par une [marque](#les-secrets) `url`. Elle marche aussi dans la réponse à `@media/resolve`, et le lecteur ne suit alors aucune redirection vers un autre hôte.
- **`update`, `close` et `status`** ne touchent que ce que ton module a ouvert.

### Être une source

Un module peut proposer des médias à la page Média et à la voix : radios, balados, serveur de musique.

```json
"media": { "source": { "title": "Radios", "icon": "radio", "search": true, "browse": true } }
```

AlbertOS appelle `call` sous des noms que l'assistant ne voit pas. Réponds en JSON dans `summary`, avec `widgets` vide :

| `tool` | `args` | `summary` |
| --- | --- | --- |
| `@media/browse` | `{ "folder": "genre/jazz", "page": 0 }` ; `folder` vide pour l'accueil | `{ "items": [ … ], "more": true }` |
| `@media/search` | `{ "text": "ici musique", "page": 0 }` | La même chose |
| `@media/resolve` | `{ "item": "b6aa8287" }` | `{ "url": "https://…", "live": true }`, ou `{ "queue": [ … ] }` pour une suite |

Un élément est `{ "id", "title", "subtitle", "cover", "folder": false }`. Un dossier a `"folder": true` et son `id` revient dans `browse`. `resolve` peut aussi rendre `title`, `subtitle`, `cover` et `headers`. Dis toujours le `genre` : `song`, `radio`, `podcast`, `book` ou `film`. Un balado, un livre ou un film reprend où la personne s'était arrêtée. `chapters`, comme `[{ "title": "Départ", "start": 0 }]` en secondes, remplace les chapitres du fichier. Les favoris gardent l'`id`, pas l'adresse : donne un `id` qui dure.

Essaie chaque question sans appareil : `scripts/essayer-module.sh radio @media/search '{"text":"jazz","page":0}'`. [Radios](../modules/radio/src/lib.rs) est un exemple complet.

## La base de données

Avec la permission `database`, le module a une base SQLite dans son propre dossier. Aucun autre module ne la lit, et il n'en voit aucune autre.

```rust
use bindings::albertos::module::database::{self, Statement, Value};

database::execute("CREATE TABLE IF NOT EXISTS stops (id TEXT PRIMARY KEY, name TEXT)", &[])?;
database::execute("INSERT OR REPLACE INTO stops VALUES (?, ?)", &[Value::Text(id), Value::Text(name)])?;
let found = database::execute("SELECT name FROM stops WHERE id = ?", &[Value::Text(wanted)])?;
```

- **Crée tes tables dans `configure`, avec `IF NOT EXISTS`.** La personne peut tout effacer depuis la page d'administration : le module doit repartir de rien. `describe` n'a pas encore de base.
- **Donne toujours les valeurs à part, avec `?`.** Un texte venu d'Internet ou du modèle, collé dans l'instruction, pourrait effacer la base.
- **Pour changer tes tables d'une version à l'autre**, lis `PRAGMA user_version`, puis mets l'ajout et le nouveau numéro dans un même `batch`. Ajoute des colonnes sans en retirer : la personne peut revenir à la version précédente.
- **La place est limitée :** 10 Mo au départ, au choix de la personne. Pleine, la base rend `full` ; lire et effacer marchent encore. Retire toi-même ce qui est vieux.
- **Un jeton obtenu par le module** se garde avec l'adresse à laquelle il sert. Si la personne change d'adresse, n'envoie pas l'ancien jeton à la nouvelle.
- **Ce n'est pas un coffre :** la base est sur le disque de l'appareil, protégée comme le reste. Un mot de passe demandé à la personne va dans un réglage [`secret`](#les-secrets). Le journal garde les instructions, sans leurs valeurs.
- **Refusés :** `ATTACH`, `VACUUM`, les tables temporaires, `BEGIN` et `COMMIT` (prends `batch`), et la plupart des `PRAGMA`. La recherche `fts5` marche.

Les réglages, eux, sont enregistrés par AlbertOS dans `modules/ID/settings.toml` ; le module les reçoit par `configure` et n'y écrit pas.

## Les tâches longues

Un appel ordinaire a 30 secondes au plus, et bloque le module. Pour un calcul de plusieurs minutes, demande la permission `background`, avec un `why` et `"optional": true` si tu peux t'en passer :

1. **`tasks.start("analyse", args, "Analyser la nuit")`** rend un numéro tout de suite. Le titre est montré à la personne, dans **Activité > Tâches**.
2. **`run("analyse", args)`** est appelée dans un second exemplaire du module. Il a la même base, le même dossier, les mêmes réglages et permissions, mais **sa propre mémoire** : passe ce qu'il lui faut dans `args`, 1 Mo au plus.
3. **`tasks.progress(part, message)`** dit où tu en es, et rend vrai quand il faut s'arrêter. Appelle-la souvent : cinq secondes après la demande, la tâche est arrêtée de force.
4. **`on_task(numéro, issue, réponse)`** arrive dans le premier exemplaire. La réponse est ce que `run` a rendu ; garde les gros résultats dans la base.

- **Une tâche à la fois par module** (`busy`), et une tâche n'en lance pas d'autres (`denied`).
- **La durée permise** est de 30 minutes. La personne peut la changer sur la page du module.
- **Rien ne repart seul.** Après une panne, un redémarrage ou un réglage changé, `on_task` reçoit `interrupted` : à toi de voir si le travail vaut d'être repris.

## Les listes

Un réglage a une seule valeur. Pour des éléments qu'on ajoute, change et retire, comme des trajets ou des arrêts, déclare une liste : la page d'administration dessine le tableau et le formulaire, et le module garde les éléments dans sa base. AlbertOS lit ce champ depuis la 0.11.0-beta.3 ; avant, il l'ignore.

```json
"lists": [{
  "name": "stops",
  "title": "Arrêts suivis",
  "hint": "Dix au plus.",
  "fields": [
    { "key": "name", "label": "Nom", "required": true },
    { "key": "days", "label": "Jours", "kind": "many", "default": ["monday"],
      "options": [{ "value": "monday", "label": "lundi" }, { "value": "tuesday", "label": "mardi" }] },
    { "key": "time", "label": "Heure", "kind": "time", "default": "08:00" }
  ]
}]
```

`kind` vaut `text` (par défaut), `time` (`08:45`), `choice`, `many`, `toggle` (`yes` ou `no`), `url`, `secret`, ou `email`, `number` et `date` comme dans un réglage. `many` donne un tableau de textes, les autres un texte. Quatre listes au plus.

- **`url`** permet son hôte, comme un réglage : pendant `check` et `save`, puis pour de bon une fois l'élément enregistré. Il prend les mêmes `for`, `ports` et `find`.
- **`secret`** est gardé par AlbertOS, pas par toi. Son identifiant arrive dans les `values` de `check` et de `save`, le temps de ce geste, puis dans `configure`, sous `lists.LISTE.ID.CHAMP`. Ne garde pas le premier. Il est oublié si l'adresse change.
- **Avec l'un ou l'autre, `save` rend `{ "id": "1" }`**, et le module est relancé après l'enregistrement.

Chaque geste arrive dans `call`, sous un nom que l'assistant ne peut pas appeler. Réponds en JSON dans `summary`, avec `widgets` vide :

| `tool` | `args` | `summary` |
| --- | --- | --- |
| `@stops/list` | `{}` | `[{ "id": "1", "title": "Travail", "detail": "Ligne 80", "values": { … } }]` |
| `@stops/check` | `{ "id": "1", "values": { … } }` | `{ "note": "Arrêt trouvé : …", "values": { … } }` |
| `@stops/save` | `{ "id": "1", "values": { … } }` | `{}` |
| `@stops/delete` | `{ "id": "1" }` | `{}` |

- **Sans `id`**, l'élément est nouveau.
- **`check` peut rendre `"fields"`** : des champs de plus, décrits comme les autres, dont les choix viennent de ce que tu as trouvé, comme les flux d'une caméra. Donne leurs valeurs de départ dans `values`.
- **`check` contrôle sans rien garder**, et peut joindre Internet. La personne lit `note`, puis enregistre les `values` que tu rends : ajoutes-y ce que tu as trouvé, comme l'identifiant d'un lieu. Une frappe de plus demande un nouveau contrôle.
- **`save` contrôle de nouveau** : la page peut être vieille.
- **Une erreur** s'affiche sous le formulaire, sans perdre la saisie.
- **La tuile est redemandée** après `save` et `delete`. Le module n'est pas relancé.

## Boutons et actions sensibles

L'assistant peut se tromper, ou suivre un texte piégé venu d'Internet. Pour ce qui ouvre, déverrouille, achète, envoie ou efface, deux moyens :

1. **`"mode": "ask"` sur l'outil** : AlbertOS affiche lui-même la demande et n'appelle le module qu'après un toucher. C'est le plus simple.
2. **Un bouton du module**, si seuls certains cas sont sensibles. `call` ne fait rien et rend deux boutons ; `on_action` agit. Le modèle ne peut pas appeler `on_action`.

```rust
widgets: json!([{ "type": "actions", "title": "Confirmation", "actions": [
    { "id": "confirm:porte", "label": "Déverrouiller la porte", "tone": "danger" },
    { "id": "cancel:porte", "label": "Annuler" },
]}]).to_string(),
summary: "Rien n'est fait : la personne doit confirmer à l'écran.".to_owned(),
```

Dès que toutes les réponses d'un tour ont un bouton `cancel`, AlbertOS arrête la conversation et dit lui-même de toucher l'écran : le modèle ne lit ton `summary` qu'une fois le choix fait. Après deux minutes, la conversation est abandonnée ; ne garde pas ta demande plus longtemps.

Un `id` qui commence par `cancel` annule, et le visage le montre. Pour le second moyen, vérifie dans `on_action` que la demande est récente, et ne l'accepte qu'une fois.

## Écrire pour un modèle de langage

- **`description` d'outil :** dis ce qu'il fait et quand l'utiliser. C'est tout ce que le modèle sait de lui.
- **Description d'un paramètre facultatif :** précise « seulement si la personne le donne », sinon le modèle invente.
- **`summary` :** des faits complets, avec unités et jours en toutes lettres. Le modèle ne voit pas les widgets et calcule mal.
- **Court :** un petit modèle local lit tout, à chaque demande. Peu d'outils, peu de texte.
- **Honnête :** si l'action attend une confirmation ou a échoué, dis-le.

**Donner une image au modèle :** mets-la dans `images`, avec un `alt` qui la nomme, si `context.supports("vision")` répond vrai. Sinon, laisse la liste vide et dis dans `summary` ce que tu sais. Quatre images au plus, 2 Mo chacune, en JPEG, PNG ou WebP ; les autres sont ignorées. La réponse change quand la personne change de modèle : demande à chaque appel. Une image ne sert que le temps de la question, et ne part vers un service en ligne que si la personne l'a permis.

## Essayer

```sh
albertos module meteo.wasm --position '{"place":"Québec","country":"CA"}' --image meteo.png forecast '{}'
```

La commande lance le fichier dans le vrai hôte, l'approuve, puis montre la description, la tuile, le résumé, les widgets, les notifications et le journal. Elle se termine en erreur dès qu'une étape échoue.

| Option | Effet |
| --- | --- |
| `--reglage CLÉ=VALEUR` | Donne un réglage |
| `--element 'LISTE={"champ":"valeur"}'` | Contrôle puis ajoute un élément à une liste |
| `--position '{…}'` | Dit où est la maison, avec `place`, `country`, `latitude`, `longitude` et `address`. Sans elle, le module reçoit `unknown` |
| `--hote HÔTE` | Permet un hôte de plus, par exemple un faux serveur local |
| `--geste ID` | Touche un bouton après l'outil |
| `--attendre SECONDES` | Laisse vivre le module, pour un WebSocket ou une tuile |
| `--langue CODE` | Langue du module, comme `en` ; sinon celle du système |
| `--theme NOM` | Thème de couleurs, donné au module et à l'image, comme `clair` ou `foret` ; sinon `ocean` |
| `--image FICHIER.png` | Dessine les widgets en 1280 × 720 |
| `--petit` | Dessine en 800 × 480 |

Un module personnel (`scope`) est essayé comme par une personne qui l'a activé.

Elle joint les vrais services et approuve tout ce que le module demande. Un outil qui agit agira pour vrai : utilise un faux serveur pour une serrure.

Un jeton écrit dans la commande reste dans l'historique de ton terminal. Lis-le plutôt d'un fichier : `--reglage token="$(cat ~/jeton)"`.

Ajoute des tests pour ce qui ne demande pas de réseau : lecture des réponses, mise en forme, réponses vides.

## Installer

L'`id` déclaré par `describe` désigne le module : une nouvelle version remplace l'ancienne et garde ses réglages, quel que soit le nom du fichier. Avant AlbertOS 0.9.0, ou sans `id`, c'est le nom du fichier `.wasm` qui compte : lettres sans accent, chiffres, `-` et `_`, 30 au plus, le même d'une version à l'autre.

Dans l'administration, **Applications > Mes applications > Installer un fichier .wasm**, choisis ton fichier, puis **Autoriser**. Une nouvelle version redemande l'accord. **Retirer cette application** efface aussi ses réglages et ses secrets.

## Fiche du magasin

`describe` peut dire trois choses de plus, que montrent le magasin et la page du module :

| Champ | Valeur |
| --- | --- |
| `author` | Qui l'a écrit. Rien ne le prouve : seule la signature le fait |
| `category` | `home`, `media`, `info`, `organize`, `security` ou `other` |
| `icon` | Une icône, par son nom, comme dans un widget |

Des images `.png` dans le dossier `images` du module montrent ses widgets, quatre au plus. Fais-les avec l'option `--image` de la commande `module`.

## Signature

AlbertOS signe les modules de ce dépôt, avec un certificat de la même autorité que les mises à jour du système. Un module signé peut se mettre à jour la nuit, si la personne le veut. Le tien n'a pas besoin de signature : il s'installe et se met à jour à la main, après un accord.

**Une version qui demande plus attend toujours un accord**, signée ou non : une permission, une adresse, un réglage `url`, un canal ou un outil de plus, un réglage qui n'est plus `secret`, ou un outil dont `mode` ou `acts` change. Évite d'en ajouter sans raison.

**Un fichier signalé comme malveillant ne se lance plus,** signé ou non. `signales.json`, à la racine de ce dépôt, dit lesquels et pourquoi ; `scripts/signaler.py` l'écrit et le signe. L'appareil compare l'empreinte SHA-256 avant même de compiler le fichier.

## Limites

| Limite | Valeur |
| --- | --- |
| Mémoire | 512 Mo, 64 Mo pendant `describe` |
| Fichier `.wasm` | 64 Mo |
| Outils | 32 |
| Durée d'un appel | 30 s, puis le module est relancé |
| Requête HTTP | 15 s, réponse de 16 Mo au plus |
| Fichiers | 16 Mo chacun ; même limite que la base |
| Base de données | 10 Mo au départ, 1 000 au plus ; 1 Mo par valeur ou par ligne |
| Une instruction SQL | 2 s, 10 000 lignes et 4 Mo de réponse |
| Un `batch` | 1 000 instructions |
| WebSockets ouverts | 4 |
| Message WebSocket | 16 Mo |
| Demandes `http.start` en cours | 4, de 60 s |
| Image d'une notification | 1 Mo ; 3 boutons |
| Widgets par réponse | 24, de 200 éléments chacun |
| Boutons à icône sur une ligne | 8 |
| Ligne de journal | 1 000 caractères |
| Rafraîchissement | 10 s au moins |

## Liste de contrôle

- [ ] `id` est le même que dans la version précédente.
- [ ] La version a monté, ses nouveautés sont écrites, et le module est compilé avec l'API actuelle.
- [ ] `describe` marche sans réseau ni réglage, et chaque permission dit à quoi elle sert.
- [ ] Le module marche encore si une permission `optional` est refusée.
- [ ] `configure` refuse un réglage inutilisable, avec une phrase claire.
- [ ] Le module repart de rien si sa base est effacée, et aucune valeur n'est collée dans une instruction SQL.
- [ ] Une panne du service donne une erreur lisible, pas une panique ni un widget vide.
- [ ] Aucun jeton dans le code, les tests, `log` ou les messages d'erreur.
- [ ] Une action sensible demande un toucher.
- [ ] Chaque sorte de notification a son canal, et le même objet garde le même `id`.
- [ ] `summary` suffit au modèle pour répondre sans voir l'écran.
- [ ] Les widgets se lisent en 800 × 480.
- [ ] Chaque langue du module est essayée avec `--langue`.
- [ ] `albertos module` réussit pour chaque outil, et les tests passent.
