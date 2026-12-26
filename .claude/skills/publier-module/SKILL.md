---
name: publier-module
description: Publier un ou plusieurs modules d'AlbertOS dans le magasin (version, nouveautés, contrôles, signature, étiquette). À utiliser quand on demande de publier, sortir ou mettre en ligne un module. Le programme et le site ont leur propre skill, dans leur dépôt.
---

# Publier un module

**Reste privé, jamais dans Git :** la clé des modules et la destination, dans `~/.config/albertos/`.

1. **API des modules.** `wit/module.wit` doit être celui de la version d'AlbertOS que les gens ont, ou vont avoir en même temps. Un module compilé pour une autre bêta serait refusé : dis-le avant de publier.
2. **Version.** Écris ce qui change pour la personne dans `modules/NOM/nouveautes.json`, dans les cinq langues, puis `scripts/version.py NOM X.Y.Z`. La règle des numéros est dans `AGENTS.md`.
3. **Permissions.** Compare `describe` avec la version publiée. Une adresse, un réglage `url`, la base de données, un canal ou un outil de plus empêche la mise à jour de la nuit et demande un accord : dis-le dans les nouveautés.
4. **Contrôles.** `scripts/verifier.sh`, en basse priorité, puis chaque outil changé avec `scripts/essayer-module.sh`. Commite.
5. **Si la personne n'a pas demandé clairement de publier, demande-lui maintenant**, avec les modules et leurs numéros.
6. **Préparer et signer :**

   ```sh
   scripts/preparer.py NOM...
   ```

   Il compile, signe la fiche, range les deux dans `modules/dist/prets` et pose l'étiquette `NOM-vX.Y.Z`. S'il dit « non signé », la clé manque : arrête et demande, car le module ne se mettrait pas à jour seul.
7. **Mettre en ligne** depuis le dépôt du site, qui vient les prendre, avec son skill `publier-site`.
8. Dis ce qui est publié, signé ou non, et ce qui n'a pas été essayé. Ne pousse rien sans qu'on le demande.
