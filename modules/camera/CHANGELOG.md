# Nouveautés de camera

Écrit par `scripts/version.py` d'après `nouveautes.json`.

## 0.4.0

- Le module suit le contrat v1.beta4 : il demande AlbertOS 0.17.0. Tes réglages restent.

## 0.3.0

- Ajoute une caméra sans taper son adresse : « Rechercher sur le réseau » montre celles qui s’annoncent.
- Demande « qui est à la porte ? » : l’assistant regarde l’image, si son modèle sait les lire.
- Le module ne voit plus le mot de passe de tes caméras : AlbertOS le place lui-même dans chaque demande, et seulement vers la caméra concernée.
- Le module suit le contrat v1.beta3 : il demande AlbertOS 0.16.0. Tes réglages restent.

## 0.2.3

- Les alertes reprennent tout de suite après un redémarrage ou une mise à jour : le module reprend son abonnement au lieu d'en ouvrir un second, que certaines caméras refusent.

## 0.2.2

- Une Tapo C100 coupe les demandes d'alertes tant qu'elle n'a rien détecté : le module ne le prend plus pour une panne, et n'en manque plus en attendant de réessayer.

## 0.2.1

- Les alertes d'une Tapo C100 tiennent : le module s'y connectait trop tôt, puis attendait jusqu'à dix minutes avant de réessayer.

## 0.2.0

- Les caméras sont une source de la page Média : choisis-en une pour voir son direct, et passe à la suivante d'un toucher.
- Corrige les alertes : une Tapo C100 envoyait ses détections sans que rien ne s'affiche.
- Demande ton accord de nouveau, pour ce droit de plus.

## 0.1.0

- Montre l'image de tes caméras ONVIF sur la page de repos, et leur direct dans la page Média.
- Te prévient d'un mouvement, d'une personne ou d'une sonnette, avec l'image du moment, selon ce que la caméra annonce.
- Demande AlbertOS 0.15.0.
