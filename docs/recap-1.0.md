# Worket 1.0 — récapitulatif

Branche : `claude/inspiring-wozniak-o8rftq` · Version : **1.0.0**

## Ce qui est livré

### Onglet Développement (par projet)
- **Environnement détecté** à partir des fichiers du projet (type, frameworks, langages, gestionnaire de paquets, scripts, port). Vous pouvez corriger la détection à la main.
- **Commandes** lancées d'un clic. La commande exacte est affichée avant de démarrer et les commandes destructrices sont confirmées. Worket n'invente aucune commande.
- **Console en direct** : port détecté, ouverture de l'adresse locale, arrêt propre du processus et de ses enfants, pas de doublons.
- **Profils de lancement** : plusieurs étapes, attente d'un port ou d'un texte, redémarrage sur échec.
- **Historique** des commandes, avec « Analyser » (assistant) ou « Créer une tâche » en cas d'échec.
- **Stack** : dépendances et versions.
- **Git** en lecture seule : branche, avance/retard, modifications, commits.
- **Déploiements** : Vercel, Netlify et GitHub Actions, lus en direct depuis leurs API.

### Dans toute l'application
- **Processus** : tout ce que Worket a lancé, avec « Tout arrêter » (sans toucher aux autres programmes).
- **Snippets** : bibliothèque globale ou par projet.
- **Réglages › Services** : jetons vérifiés puis rangés dans le coffre Windows, jamais affichés ni envoyés à l'assistant.
- **Accueil personnalisable** (widgets).

### Assistant
- Il lit l'environnement, les commandes, leurs sorties (secrets masqués), Git et les snippets.
- Il peut **proposer une commande** : elle s'exécute seulement après votre clic.

### Graphe de l'écosystème (après la 1.0.0)
- Vues : **Écosystème, Projet, Technologies, Connaissances, Dépendances**.
- Liens tirés uniquement de vos données :
  - technologies, étiquettes, services, dépôts GitHub ;
  - éléments rattachés à un projet ;
  - dépendances entre projets.
- **Liens manuels**, dessinés différemment (épais, en pointillés).
- **Découvertes** : les technologies ou services partagés par plusieurs projets.
- Filtres, recherche, zoom, déplacement, dépliage d'un projet (double-clic).

## Vérifications
- Tests : 150 côté Rust et 64 côté interface.
- La CI Linux et Windows passe sur le commit 1.0.0. Je n'ai pas vu son résultat pour le commit du graphe.
- Vérifié dans l'application :
  - l'onglet Développement, les Processus, Git, les Snippets, la liste des projets ;
  - le graphe : vue globale et dépliage d'un projet (sur les 2 projets de démonstration).
- **Non vérifié** :
  - Services et Déploiements avec de vrais jetons ;
  - les Découvertes et la vue Dépendances avec de vrais résultats : les 2 projets de démonstration n'ont rien en commun ;
  - la création d'un lien manuel dans l'application : seuls les tests automatiques la couvrent.

## Pas encore fait
- Instantanés et comparaison d'historique.
- Automatisations au-delà des profils de lancement.
- Déclencher un déploiement depuis Worket (lecture seule voulue), Cloudflare Pages.
- Coloration, favoris et import/export des snippets.

## Publier la version
1. Sur GitHub : **Actions › Release › Run workflow**, branche `claude/inspiring-wozniak-o8rftq`.
2. Le workflow crée le tag `v1.0.0` et publie l'installateur Windows avec les notes de `docs/releases/1.0.0.md`.
3. Pour les mises à jour automatiques, ajoutez d'abord le secret `TAURI_SIGNING_PRIVATE_KEY` au dépôt.

Note : le graphe a été ajouté après la rédaction des notes de version 1.0.0, il n'y figure donc pas.
