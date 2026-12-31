# Nouveautés de google-maps

Écrit par `scripts/version.py` d'après `nouveautes.json`.

## 0.6.0

- L’adresse de la maison se règle seulement dans Réglages > Maison > Position, même écrite à la main : le champ de l’application disparaît. Permets « Exacte » à Google Maps pour que tes trajets partent de chez toi.
- Google cherche ton adresse dans ton pays, autour de la position de la maison, et non plus dans le monde entier.
- Si l’adresse manque, l’application dit pourquoi : la permission, ou l’adresse à compléter.
- Chercher un lieu, ou un trajet entre deux autres endroits, marche sans l’adresse de la maison.
- Un trajet qui revient à la maison suit un changement d’adresse.
- Le fuseau horaire est celui de l’appareil.

## 0.5.0

- Laisse l’adresse de la maison vide : tes trajets partent de celle de Maison > Position, si tu le permets.
- Le module suit le contrat v1.beta4 : il demande AlbertOS 0.17.0. Tes réglages restent.

## 0.4.0

- Le module ne voit plus ta clé : AlbertOS la place lui-même dans chaque demande, et seulement vers Google.
- Le module suit le contrat v1.beta3 : il demande AlbertOS 0.16.0. Tes réglages restent.

## 0.3.0

- Le module suit le contrat v1.beta2 : il demande AlbertOS 0.15.0. Tes réglages restent.

## 0.2.0

- Le module s'appelle Google Maps, et n'est plus « Trajets » pour l'appareil : retire l'ancien, puis remets ta clé, ton adresse et tes trajets.
- Gère tes trajets dans la page d'administration : nom, adresse, jours et heure, avec le lieu trouvé par Google à vérifier avant d'enregistrer. Demande AlbertOS 0.11.0.
- Pour un lieu comme « bureau » ou « école », Albert demande l'adresse au lieu de choisir un commerce qui porte ce mot.

## 0.1.1

- Le module ménage tes appels à Google : il attend de plus en plus après un échec, ne redemande pas un lieu sans route, et s'arrête de lui-même à 150 appels de trajet par jour.

## 0.1.0

- Cherche un lieu, donne la durée d'un trajet avec le trafic et sa carte, et suit tes trajets réguliers : une notification te dit quand partir. Demande une clé Google Maps.
