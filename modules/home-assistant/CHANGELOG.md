# Nouveautés de home-assistant

Écrit par `scripts/version.py` d'après `nouveautes.json`.

## 0.6.0

- Albert reconnaît tes entités par leurs alias, par le nom de leur appareil et par leur pièce, alias compris, tels que Home Assistant les connaît.
- Tes scripts se lancent comme tes scènes, dans une carte « Scènes et scripts » en tête, même s’ils ne sont dans aucune pièce.
- Si tu n’as jamais changé « Entités commandables », les scripts y sont ajoutés. Ils demandent un toucher à l’écran, sauf si tu as choisi « Lancer sans demander ».
- Dans une maison de plus de 20 pièces, la carte « Autres » n’est plus coupée.
- Le module suit le contrat v1.beta4 : il demande AlbertOS 0.17.0. Tes réglages restent.

## 0.5.0

- Trouve ton serveur sans taper son adresse, avec « Rechercher sur le réseau ».
- Le module ne voit plus ton jeton : AlbertOS le place lui-même dans chaque demande, et seulement vers l’adresse de Home Assistant.
- Le module suit le contrat v1.beta3 : il demande AlbertOS 0.16.0. Tes réglages restent.

## 0.4.0

- Le module suit le contrat v1.beta2 : il demande AlbertOS 0.15.0. Tes réglages restent.

## 0.3.0

- Le module suit le contrat v1.beta1 : il demande AlbertOS 0.11.0. Tes réglages restent.

## 0.2.3

- Le module porte son identifiant : à partir d’AlbertOS 0.9.0, une nouvelle version le met à jour même si le fichier a changé de nom.

## 0.2.2

- Le réglage « Entités commandables », qui donne ses boutons à un appareil, est maintenant juste sous « Entités visibles », et chacun dit ce qu’il fait.
- Sur une nouvelle installation, les ventilateurs se commandent sans rien régler.

## 0.2.1

- Le bouton de marche d’un ventilateur est toujours près de son nom ; le sens et l’oscillation n’apparaissent que lorsqu’il tourne.
- Une lampe à effets n’a plus le bouton d’un ventilateur, qui échouait toujours.
- Le module s’appelle maintenant Home Assistant.

## 0.2.0

- Les lampes de couleur se règlent depuis leur carte ou à la voix : intensité, couleur, blanc chaud ou froid.
- Plus d’appareils se commandent : position et inclinaison des volets, oscillation des ventilateurs, humidité, aspirateurs, nombres, listes, mises à jour et alarmes sans code.
- Les entités masquées dans Home Assistant ne sont plus montrées, et chaque capteur est arrondi comme dans Home Assistant.

## 0.1.0

- Lumières, capteurs, chauffage et serrures de Home Assistant, à la voix et à l’écran.
