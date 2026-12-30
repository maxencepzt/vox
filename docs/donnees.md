# Les données et la confidentialité

## Où sont les données

Tout est dans le dossier local de l'app :

| Système | Dossier                                           |
| ------- | ------------------------------------------------- |
| macOS   | `~/Library/Application Support/fr.maxencepzt.vox` |
| Windows | `%LOCALAPPDATA%\fr.maxencepzt.vox`                |
| Linux   | `~/.local/share/fr.maxencepzt.vox`                |

`vox.db` est une base SQLite, `models/` contient les modèles. Une copie de développement utilise le même dossier que l'app installée.

## La base (`db.rs`)

| Table         | Contenu                                                                                 |
| ------------- | --------------------------------------------------------------------------------------- |
| `settings`    | Les réglages, en un seul bloc JSON. Une valeur illisible revient au réglage par défaut. |
| `phrases`     | Les textes dictés, gardés 30 jours par défaut.                                          |
| `dictations`  | Pour chaque dictée : heure, app, nombre de mots, durée. Aucun texte.                    |
| `fillers`     | Le nombre de « du coup », « en fait »… par jour.                                        |
| `apps`        | Le nom et l'icône des apps où on a dicté.                                               |
| `files`       | Les fichiers transcrits et leur texte.                                                  |
| `connections` | Le journal réseau montré dans les réglages.                                             |

Les phrases et les chiffres sont séparés exprès : effacer l'historique garde les statistiques, qui ne contiennent aucun texte.

**Effacer veut dire effacer.** `secure_delete` écrase le texte dans le fichier, et `wipe_journal` vide le journal de SQLite, qui en garderait une copie. Tout code qui supprime du texte doit appeler `wipe_journal`.

## Les statistiques

Rust donne les dictées brutes, `src/lib/stats.ts` calcule tout le reste. Le temps gagné suit une formule simple : `mots ÷ vitesse au clavier − temps de parole`. La vitesse vaut 40 mots par minute par défaut et se règle.

## Le réseau

Vox ne se connecte que pour deux raisons :

| Quand                                   | Vers             | Code         |
| --------------------------------------- | ---------------- | ------------ |
| L'utilisateur télécharge un modèle      | `huggingface.co` | `models.rs`  |
| Vox cherche ou installe une mise à jour | `github.com`     | `updates.rs` |

Aucun texte, aucun son et aucune statistique ne partent. Pour ajouter une connexion, trois choses sont obligatoires :

1. Refuser si `settings.offline` est actif.
2. L'inscrire dans le journal, avec `db::log_connection`.
3. Le dire dans les réglages, le README et cette page.

La politique de sécurité de `tauri.conf.json` empêche aussi l'interface de contacter un site : seul le code Rust le peut.
