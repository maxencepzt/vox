# Vox

Dictée vocale 100 % locale pour macOS, Windows et Linux. Tu appuies sur un raccourci, tu parles, le texte arrive dans l'app où tu écrivais. Rien ne quitte ta machine.

- Modèles à télécharger dans l'app : Parakeet V3, Cohere Transcribe, Whisper. Un modèle whisper.cpp (`.bin`) peut aussi s'importer.
- Historique, statistiques, dictionnaire personnel, transcription de fichiers audio et vidéo.
- Deux raisons de se connecter : télécharger un modèle, quand tu le demandes, et chercher une mise à jour, toutes les six heures. Rien d'autre n'est envoyé, et le mode hors ligne coupe les deux.

## Lancer Vox

Il faut [Rust](https://rustup.rs), [pnpm](https://pnpm.io), Node 24 et CMake.

```sh
pnpm install
pnpm tauri dev     # développement
pnpm tauri build   # installateur, dans src-tauri/target/release/bundle
```

Sous Linux, installe aussi les paquets listés dans `.github/workflows/ci.yml`.

## Premier usage

1. Écran Modèles : télécharge Parakeet V3 (660 Mo), le plus rapide en français.
2. Appuie sur ⌥ Espace (Ctrl Maj Espace ailleurs que sur macOS), parle, puis appuie encore. Ou garde les touches enfoncées et relâche à la fin. Sur macOS, le raccourci peut se passer de lettre, comme ⌃ ⌥ ⌘.
3. Le texte se colle dans le champ actif et la petite fenêtre se ferme. Sans champ, elle reste : glisse-la là où tu veux le texte.
4. Sur macOS, Vox demande au lancement les deux accès dont il a besoin : le micro, et le droit de coller dans les autres apps. Depuis macOS 27.3, « Ignorer les protections système » vaut pour toutes les apps, « Choisir des apps » seulement pour celles que tu coches. Ailleurs, Vox copie le texte et te le dit.

Fermer la fenêtre laisse Vox écouter le raccourci. On quitte depuis son icône, dans la barre des menus ou la zone de notification.

## Limites connues

- **macOS** : l'app n'est pas signée avec un compte Apple. À la première ouverture, il faut l'autoriser dans Réglages Système, Confidentialité et sécurité. Les versions publiées visent les Mac Apple Silicon. Une version construite à la main perd le droit de coller à chaque reconstruction : Vox le redemande au lancement.
- **Windows** : sans signature, SmartScreen affiche un avertissement à l'installation.
- **Linux** : Ubuntu 24.04 ou équivalent (glibc 2.38), en session X11. Wayland ne permet ni le raccourci global ni le placement de la fenêtre de dictée. Dans un terminal, le texte n'est pas collé tout seul : il reste dans le presse-papiers, Ctrl Maj V le colle.
- Les fichiers audio en Opus, comme les messages vocaux WhatsApp, ne sont pas lus.

## Publier une version

1. Augmente `version` dans `src-tauri/tauri.conf.json`, par une PR.
2. Sur `main` à jour, lance `scripts/release.sh`.

Le script construit macOS sur place, GitHub construit Windows et Linux, puis la version sort d'un coup. Chaque Vox installé la propose dans sa barre latérale et dans le menu de son icône, et l'installe quand on clique.

Il faut deux choses qui ne sont pas dans le dépôt : la clé `~/.tauri/vox.key`, dont le secret GitHub `TAURI_SIGNING_PRIVATE_KEY` est une copie, et le certificat « Vox » du trousseau. **Garde une copie de la clé** : sans elle, les Vox déjà installés refusent toutes les mises à jour suivantes. Sans le certificat, macOS redemande les accès au micro et au collage.

## Vérifications

```sh
pnpm lint && pnpm check && pnpm test && pnpm build
cd src-tauri && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
```
