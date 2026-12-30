# Home Assistant

**Français** · [English](README.en.md) · [Español](README.es.md) · [Italiano](README.it.md) · [Português](README.pt.md)

Lumières, capteurs, chauffage, serrures et autres appareils de ton [Home Assistant](https://www.home-assistant.io), à l'écran et à la voix.

## Ce que tu peux dire

- « Allume la lampe du salon. »
- « Mets le salon en bleu. »
- « Quelle température fait-il dans la chambre ? »

## Relier Home Assistant

1. Dans ton profil Home Assistant, page Sécurité, crée un jeton d'accès de longue durée.
2. Colle-le dans **Jeton d'accès longue durée**, avec l'**Adresse de Home Assistant**.
3. Choisis tes entités, par exemple `light.*, climate.salon`.

## Réglages

- **Entités visibles :** affichées et lues par l'assistant, sans bouton.
- **Entités commandables :** affichées avec leurs boutons, et commandées par l'assistant.
- **Entités affichées en permanence :** celles de la page de repos. Vide, elle montre les scènes, les scripts et les 40 premiers appareils.

Albert reconnaît une entité par son nom, ses alias, le nom de son appareil ou sa pièce, tels que Home Assistant les connaît. Ajoute un alias dans Home Assistant, dans les réglages de l'entité, pour l'appeler autrement.

## Sécurité

Les serrures, alarmes, garages et scènes demandent un toucher à l'écran : l'assistant seul ne peut pas les actionner. Les scènes peuvent être libérées dans les réglages.

## Tes données

Le module ne joint que l'adresse de ton Home Assistant.
