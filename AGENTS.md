# Instructions pour les agents

Vox est une app de dictée 100 % locale, en Rust (Tauri 2) et Svelte 5, pour macOS, Windows et Linux.

Lis [CONTRIBUTING.md](CONTRIBUTING.md) avant de modifier quoi que ce soit : organisation du code, règles, recettes et circuit d'une PR. Lis ensuite la page de `docs/` du sujet que tu touches. Elle explique les choix et les pièges que le code seul ne montre pas.

## À respecter

- Ne travaille jamais sur `main` (production) ni sur `develop` (préproduction). Une branche et une PR vers `develop` par thème, des commits atomiques.
- Lance toutes les vérifications avant de proposer un commit, et n'écris que ce qui a vraiment tourné.
- Mets à jour la page de `docs/` concernée dans la même PR.
- Dans la description de la PR, explique comment la fonctionnalité marche de bout en bout, avec un exemple.
- Pas de dépendance, d'option ou d'abstraction qui n'a pas été demandée.

## Pièges fréquents

- Une copie de développement partage l'identifiant et les données du Vox installé : même base, mêmes modèles, mêmes accès macOS. Le bouton « Autoriser » remet à zéro l'accès de collage des deux.
- Une nouvelle commande doit être ajoutée à `generate_handler!` dans `lib.rs`, sinon l'appel échoue seulement à l'exécution.
- Une fenêtre cachée fige ses animations CSS sur macOS : ne fais dépendre aucune information d'une animation.
- `scripts/release.sh` publie pour tous les utilisateurs. Ne le lance que si on te le demande.
