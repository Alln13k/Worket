# Worket

L'espace de travail local pour tous vos projets, sous Windows 10/11.
Chaque projet est relié à un vrai dossier. Worket garde ses notes, objectifs,
ressources et son « DNA », enregistre ce qui s'y passe et vous dit honnêtement
où vous en étiez quand vous revenez.

Tout reste sur votre ordinateur : pas de compte, pas de cloud, pas de télémétrie.

## Installer

1. Ouvrez la page [Releases](https://github.com/alln13k/worket/releases/latest).
2. Téléchargez `Worket_x.y.z_x64-setup.exe` et lancez-le. L'installation se fait
   dans votre profil utilisateur, sans droits administrateur.

## Mises à jour

Worket vérifie au démarrage, puis toutes les 6 heures, si une nouvelle version a
été publiée sur GitHub. Si oui, un bandeau propose de l'installer : Worket
termine proprement votre session, télécharge la mise à jour, l'installe et
redémarre. Vous pouvez aussi vérifier à la main dans **Réglages → Mises à jour**.

## Où sont mes données ?

- Base Worket : `%APPDATA%\com.worket.app\worket.db`
- Sauvegardes quotidiennes : `%APPDATA%\com.worket.app\backups\`

Worket n'écrit jamais dans vos dossiers de projet, sauf quand vous créez,
renommez ou déplacez un fichier vous-même. Les suppressions vont dans la
Corbeille de Windows.

## Développer

Prérequis : Node 22, Rust stable, et sous Windows les outils de build C++ et WebView2.

```bash
npm ci
```

```bash
npm run tauri dev
```

Vérifications (les mêmes que la CI) :

```bash
npm run typecheck && npm test && npm run build
```

```bash
cd src-tauri && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
```

## Publier une version

Une seule fois : ajoutez la clé privée de signature des mises à jour dans les
secrets du dépôt sous le nom `TAURI_SIGNING_PRIVATE_KEY` (la clé publique
correspondante est déjà dans `src-tauri/tauri.conf.json`).

Ensuite, pour chaque version :

1. Augmentez `version` dans `package.json`, `src-tauri/Cargo.toml` et `src-tauri/tauri.conf.json`.
2. Créez et poussez le tag :

```bash
git tag v1.0.0
```

```bash
git push origin v1.0.0
```

Le workflow `Release` construit l'installateur sur Windows, signe les fichiers
de mise à jour et publie la release avec `latest.json`. Les copies installées
la proposent ensuite automatiquement.
