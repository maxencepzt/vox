# Contribuer

Ce guide explique comment Vox est construit et comment le modifier, de la branche au merge. Pour l'installer et le lancer, vois le [README](README.md). Le fonctionnement détaillé de chaque partie est dans [`docs/`](#comment-ça-marche).

## Comment ça marche

Vox est une app [Tauri](https://tauri.app) : le code Rust fait le travail (micro, modèles, collage, base), une interface Svelte l'affiche. Les deux se parlent de deux façons.

- **Une commande** part de l'interface et attend une réponse : `api.deletePhrase(3)` appelle `delete_phrase` dans `src-tauri/src/commands.rs`.
- **Un événement** part de Rust pour prévenir l'interface : après une dictée, Rust émet `phrases` et l'historique se recharge.

Exemple complet, quand on dicte « je prends dix minutes de retard » dans Mail :

1. `shortcut.rs` reçoit l'appui et envoie un ordre au fil de dictée (`dictation.rs`).
2. `audio.rs` ouvre le micro, `overlay.rs` montre la petite fenêtre, et le modèle se charge pendant qu'on parle.
3. Au deuxième appui, `engine.rs` transcrit, `text.rs` coupe les répétitions et `dictionary.rs` corrige les mots. Si la relecture est activée, `cleanup.rs` repasse dessus.
4. `cursor.rs` l'adapte à la phrase déjà commencée, puis `target.rs` le colle dans Mail et remet l'ancien contenu du presse-papiers.
5. `history.rs` enregistre la phrase, et l'accueil comme l'historique se mettent à jour.

| Sujet                                               | Page                                         |
| --------------------------------------------------- | -------------------------------------------- |
| Raccourci, micro, transcription, nettoyage, fenêtre | [docs/dictee.md](docs/dictee.md)             |
| Collage et accès demandés par macOS                 | [docs/collage.md](docs/collage.md)           |
| Catalogue, téléchargement, fichiers audio et vidéo  | [docs/modeles.md](docs/modeles.md)           |
| Base locale, historique, statistiques, réseau       | [docs/donnees.md](docs/donnees.md)           |
| Écrans, couleurs, composants                        | [docs/interface.md](docs/interface.md)       |
| Mises à jour, signature, publication                | [docs/mises-a-jour.md](docs/mises-a-jour.md) |

## Organisation du code

| Dossier                           | Rôle                                                                     |
| --------------------------------- | ------------------------------------------------------------------------ |
| `src/screens/`                    | Un fichier par écran : accueil, historique, fichiers, modèles, etc.      |
| `src/overlay/`                    | La petite fenêtre de dictée, une page à part (`overlay.html`).           |
| `src/lib/`                        | Ce que les écrans partagent : appels à Rust, réglages, formats, calculs. |
| `src/app.css`                     | Couleurs, ombres et classes communes (`.card`, `.btn`, `.field`).        |
| `src-tauri/src/commands.rs`       | Toutes les commandes appelées par l'interface.                           |
| `src-tauri/src/`                  | Un fichier par sujet. Le commentaire en tête de fichier dit lequel.      |
| `src-tauri/tauri.conf.json`       | Fenêtre, version, installateurs, adresse des mises à jour.               |
| `src-tauri/tauri.macos.conf.json` | Ce qui change sur macOS seulement.                                       |
| `.github/workflows/`              | `ci.yml` vérifie chaque PR, `package.yml` construit les installateurs.   |

## Proposer une modification

Deux branches restent en permanence :

- `develop` est la préproduction. C'est la branche par défaut, toutes les PR la visent.
- `main` est la production : le code de la dernière version publiée, ou de celle qui part. Elle n'avance que par une PR de `develop` vers `main`, au moment de [publier](docs/mises-a-jour.md#publier).

1. Pars d'un `develop` à jour et crée une branche `<type>/<description-courte>`, par exemple `feat/export-pdf` ou `fix/overlay-close`.
2. Fais de petits commits, un sujet par commit. Chacun doit compiler et passer les vérifications tout seul. Le message suit [Conventional Commits](https://www.conventionalcommits.org/fr/), en anglais : `feat(overlay): show the elapsed time`.
3. Lance [toutes les vérifications](#vérifications).
4. Mets à jour la page de `docs/` concernée, dans la même PR.
5. Ouvre la PR vers `develop`, un seul thème par PR.

Les deux sont protégées : tout passe par une PR, personne n'y pousse directement et elles ne se suppriment pas. Quand les contrôles GitHub sont verts, toute personne qui a l'accès en écriture peut fusionner, sa propre PR comprise. GitHub supprime une branche de travail dès qu'elle est fusionnée ; supprime aussi ta copie locale avec `git branch -d <branche>`. Demande une relecture si un choix te paraît discutable. Le contrôle SonarCloud ne compte pas.

### Écrire la description d'une PR

GitHub propose les sections à remplir. La description doit permettre à quelqu'un qui ne connaît pas le sujet de comprendre sans lire le diff :

- **Contexte** : le problème, avec un exemple concret vécu par l'utilisateur.
- **Ce qui a été fait** : une puce par changement, avec le fichier, ce qu'il fait et pourquoi ce choix.
- **Comment ça marche** : le parcours de bout en bout. Qui appelle quoi, dans quel ordre, et ce qui se passe en cas d'erreur.
- **Vérification** : seulement ce qui a vraiment tourné, et sur quel système.
- **Points d'attention** : les limites connues et ce qui a été laissé de côté.

Ajoute des captures, en clair et en sombre, dès que l'interface change.

## Vérifications

```sh
pnpm lint && pnpm check && pnpm test && pnpm build
cd src-tauri && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
```

La CI lance la même chose, l'interface sur Linux et Rust sur Linux et Windows. **Elle ne vérifie pas macOS** : pour un changement qui touche au code macOS, lance les tests Rust sur un Mac.

Trois tests Rust sont ignorés, car ils ont besoin du réseau, de modèles téléchargés ou de fichiers audio. `grep -rn -B3 "#\[ignore" src-tauri/src` montre les commandes.

## Règles du code

- **Le plus petit changement complet.** Pas d'option, d'abstraction ou de dépendance « pour plus tard ». Regarde d'abord si le projet a déjà ce qu'il te faut.
- **Commentaires en français**, seulement pour ce que le code ne dit pas : un choix, un piège, une bizarrerie du système.
- **`shortcut:`** marque un raccourci assumé, avec sa limite et quand le reprendre. `grep -rn "shortcut:" src src-tauri/src` en donne la liste.
- **Textes de l'app** en français, au tutoiement, courts. Un message d'erreur dit quoi faire.
- **Rien ne sort de la machine.** Toute nouvelle connexion doit respecter le mode hors ligne et apparaître dans le journal réseau (voir [docs/donnees.md](docs/donnees.md)).
- **Trois systèmes.** Le code propre à un système est derrière `#[cfg(target_os = "…")]`. Une limite sur l'un d'eux se note dans le README.
- **Aucun secret** dans le dépôt, qui est public : ni clé, ni certificat, ni adresse mail.

## Recettes

### Ajouter une commande

1. Écris la fonction dans `commands.rs`, avec `#[tauri::command]`. Elle répond `Answer<T>`, et ses erreurs passent par `said("Phrase non supprimée")` pour rester lisibles.
2. Ajoute-la à la liste `generate_handler!` de `lib.rs`. Un oubli ne se voit qu'à l'exécution.
3. Ajoute l'appel typé dans `src/lib/api.ts`. L'interface écrit les paramètres en `camelCase`, Rust les reçoit en `snake_case`.
4. Dans un écran, appelle-la avec `attempt(api.maCommande())` : une erreur s'affiche toute seule en bas de la fenêtre.

### Ajouter un réglage

1. Ajoute le champ et sa valeur par défaut dans `src-tauri/src/settings.rs`. Les réglages déjà enregistrés prennent la valeur par défaut, sans migration.
2. Ajoute-le dans `Settings` (`src/lib/api.ts`) et dans les valeurs de départ de `src/lib/settings.svelte.ts`.
3. Lis-le avec `settings.current`, change-le avec `settings.change({ … })`.

### Changer la base

Ajoute un bloc à la fin de `MIGRATIONS`, dans `db.rs`. Ne modifie jamais un bloc existant : il a déjà tourné chez les utilisateurs.

### Ajouter un modèle au catalogue

Voir [docs/modeles.md](docs/modeles.md#ajouter-un-modèle).
