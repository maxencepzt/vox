# Vox

Dictée vocale 100 % locale pour macOS, Windows et Linux. Tu appuies sur un raccourci, tu parles, le texte arrive dans l'app où tu écrivais. Rien ne quitte ta machine.

- Modèles à télécharger dans l'app : Parakeet V3, Cohere Transcribe, Whisper. Un modèle whisper.cpp (`.bin`) peut aussi s'importer.
- Historique, statistiques, dictionnaire personnel, transcription de fichiers audio et vidéo.
- Une seule raison de se connecter : télécharger un modèle, quand tu le demandes. Le mode hors ligne coupe même ça.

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
3. macOS demande le micro à la première dictée. Pour que le texte se colle tout seul, va dans Réglages, « Coller à ta place ». Sans cette autorisation, Vox copie seulement le texte.

Fermer la fenêtre laisse Vox écouter le raccourci. On quitte depuis son icône, dans la barre des menus ou la zone de notification.

## Limites connues

- **macOS** : l'app n'est pas signée avec un compte Apple. Après une reconstruction, macOS peut redemander l'autorisation Accessibilité : retire Vox de la liste, puis ajoute-la de nouveau.
- **Windows** : sans signature, SmartScreen affiche un avertissement à l'installation.
- **Linux** : Ubuntu 24.04 ou équivalent (glibc 2.38), en session X11. Wayland ne permet ni le raccourci global ni le placement de la fenêtre de dictée. Dans un terminal, le texte n'est pas collé tout seul : il reste dans le presse-papiers, Ctrl Maj V le colle.
- Les fichiers audio en Opus, comme les messages vocaux WhatsApp, ne sont pas lus.

## Vérifications

```sh
pnpm lint && pnpm check && pnpm test && pnpm build
cd src-tauri && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
```
