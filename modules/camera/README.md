# Caméras

**Français** · [English](README.en.md) · [Español](README.es.md) · [Italiano](README.it.md) · [Português](README.pt.md)

Tes caméras ONVIF : une image sur la page de repos, le direct dans la page Média, et une alerte quand quelque chose bouge.

## Ce que tu peux dire

- « Montre-moi la cour. »
- « Quelles caméras j'ai ? »
- « Tourne la caméra du garage vers la porte. »
- « Qui est à la porte ? », « Il y a une auto dans la cour ? » : avec un modèle qui lit les images.

## Voir le direct

**Média > Caméras**, puis touche une caméra. **Suivant** passe à la prochaine. Le bouton de la page de repos et la voix l'ouvrent aussi.

## Ajouter une caméra

1. Dans l'application de la caméra, active **ONVIF** si c'est un réglage, et crée un **compte de caméra**. Pour une Tapo : **Paramètres avancés > Compte de la caméra**. Ce n'est pas ton compte chez la marque.
2. Dans l'administration, ouvre **Applications > Caméras > Tes caméras**, puis **Ajouter**.
3. Donne un nom, l'adresse avec le port ONVIF (`http://192.168.1.49:2020` pour une Tapo, souvent le port 80 ailleurs), le compte et le mot de passe.
4. **Vérifier** interroge la caméra et prend une image. Le formulaire montre ensuite seulement ce que cette caméra permet.
5. Règle, puis **Enregistrer**. Quatre caméras au plus.

Donne à la caméra une adresse fixe dans ton routeur : sinon, elle peut en changer.

## Réglages

- **Image sur la page de repos :** à quelle fréquence la renouveler, ou aucune image.
- **D'où vient l'image :** l'image fixe de la caméra si elle en donne une, sinon un de ses flux. Le plus léger suffit.
- **Flux du direct :** celui que tu regardes. En 1080p ou moins, de préférence.
- **Me prévenir :** les sortes que la caméra annonce : mouvement, personne, véhicule, intrusion, ligne franchie, caméra masquée, sonnette. Aucune au départ. Certaines sont aussi à activer dans l'application de la caméra.
- **Entre deux alertes, au moins :** pour ne pas être dérangé sans cesse. La neige et les phares déclenchent souvent le simple mouvement ; **Personne** est plus sûr.

Chaque sorte se règle aussi comme une notification : affichée, silencieuse, analysée ou ignorée.

## Si ça ne marche pas

| Message | À faire |
| --- | --- |
| La caméra refuse ce compte | Prends le compte de la caméra, pas celui de la marque |
| Autre chose que de l'ONVIF | Vérifie le port ; active ONVIF dans l'application |
| Son image ne vient pas | Essaie de fermer les autres applications qui la regardent : beaucoup de caméras n'acceptent que deux ou trois flux |
| Aucune alerte n'arrive | Active cette détection dans l'application de la caméra |

## Tes données

Tout reste chez toi : le module ne parle qu'à tes caméras. Rien n'est enregistré, sauf la dernière image, en mémoire. AlbertOS garde les mots de passe et ne les réaffiche pas.
