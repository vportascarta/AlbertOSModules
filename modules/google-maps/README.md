# Google Maps

**Français** · [English](README.en.md) · [Español](README.es.md) · [Italiano](README.it.md) · [Português](README.pt.md)

Lieux, durées de trajet en voiture avec le trafic, et heure de départ de tes trajets réguliers, par Google Maps.

## Ce que tu peux dire

- « La pharmacie du coin est-elle ouverte ? »
- « Combien de temps pour aller à l'aéroport ? »
- « Ajoute un trajet Travail vers le 100 rue Principale, arrivée à 9 h en semaine. »
- « Retire le trajet Travail. »

## Obtenir une clé Google Maps

Google demande un compte de facturation, même si tu restes dans ses appels gratuits.

1. Crée un projet dans [Google Cloud](https://console.cloud.google.com/projectselector2/home/dashboard).
2. Relie-le à un [compte de facturation](https://console.cloud.google.com/project/_/billing).
3. Dans la [liste des services](https://console.cloud.google.com/project/_/google/maps-apis/api-list), active **Places API (New)**, **Routes API** et **Maps Static API**.
4. Sur la page des [clés](https://console.cloud.google.com/projectselector/google/maps-apis/credentials), crée une clé d'API et limite-la à ces trois services.
5. Sur la page des [quotas](https://console.cloud.google.com/project/_/google/maps-apis/quotas), fixe une limite par jour à chaque service, comme dans le tableau.

| Service | Appels par jour |
| --- | --- |
| Places API (New), text search | 32 |
| Routes API, Compute Routes | 160 |
| Maps Static API | 320 |

Pour Maps Static API, règle les deux lignes « par jour », avec et sans signature. Une fois la limite atteinte, Google refuse les appels jusqu'au lendemain. Une alerte de budget, elle, n'arrête pas la dépense.

## Réglages

- **Clé Google Maps :** la clé que tu viens de créer.
- **Avance :** le temps gardé en plus du trajet, pour sortir et te garer.

L'adresse de la maison se règle une seule fois, dans **Réglages > Maison > Position**. Permets **Exacte** à Google Maps dans **Réglages > Applications > Permissions** : tes trajets partent alors de chez toi. Une adresse écrite à la main convient aussi, avec sa ville.

## Tes trajets réguliers

- Ajoute-les à la voix, ou dans l'administration : **Applications > Google Maps > Trajets réguliers**. La page te montre le lieu trouvé par Google avant d'enregistrer.
- Le module suit le trafic dès 90 minutes avant le départ, et sonne quand il faut partir.
- **C'est parti** et **Pas cette fois** arrêtent les rappels de ce trajet pour la journée.
- Les notifications **Heure de départ** et **Trafic inhabituel** se règlent à part. La seconde est silencieuse au départ.
- Dix trajets au plus.

## Tes données

Google reçoit l'adresse de la maison, les lieux que tu cherches et ceux de tes trajets. Les trajets restent dans l'appareil.
