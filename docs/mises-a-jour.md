# Les mises à jour et la publication

## Ce qui se passe chez l'utilisateur

1. Au lancement, puis toutes les six heures, `updates.rs` lit `latest.json` dans la dernière version publiée sur GitHub. En cas d'échec, il réessaie un quart d'heure plus tard, sans message. Le mode hors ligne coupe tout.
2. Si la version est plus récente, l'interface reçoit l'événement `update`. Le bouton « Vox x.y.z est prêt » apparaît dans la barre latérale (`src/Update.svelte`), et une ligne dans le menu de l'icône.
3. Au clic, le fichier est téléchargé et sa signature vérifiée. Un fichier modifié est refusé.
4. L'installation attend la fin de la dictée en cours (`Order::WhenIdle`), pour ne perdre aucun texte. Elle est refusée au départ si un fichier est en transcription.
5. Vox se remplace et redémarre. Sous Windows, c'est l'installateur qui s'en charge.

Rien ne s'installe sans un clic. Une copie de développement ne cherche pas de mise à jour.

## Deux signatures différentes

| Signature          | Où est le secret                                                             | À quoi elle sert                                                   |
| ------------------ | ---------------------------------------------------------------------------- | ------------------------------------------------------------------ |
| Clé de mise à jour | `~/.tauri/vox.key`, copiée dans le secret GitHub `TAURI_SIGNING_PRIVATE_KEY` | Prouver que le fichier vient bien de nous, sur les trois systèmes. |
| Certificat « Vox » | Trousseau du Mac qui publie                                                  | Garder les accès macOS (micro, collage) d'une version à l'autre.   |

La clé publique est dans `tauri.conf.json`. **Perdre la clé privée bloque toutes les mises à jour** : les apps installées n'accepteraient plus rien. Le certificat est créé par nous, pas par Apple : macOS demande donc une confirmation à la première ouverture.

## Publier

1. Augmente `version` dans `src-tauri/tauri.conf.json`, par une PR vers `develop`.
2. Ouvre une PR de `develop` vers `main` et fusionne-la avec un commit de merge, pas un squash : les deux branches gardent ainsi le même historique.
3. Sur `main` à jour, lance `scripts/release.sh`, sur le Mac qui a la clé et le certificat.

Le script construit macOS sur place, crée une version en brouillon et pousse le tag `vX.Y.Z`. Le tag lance `package.yml`, qui construit Windows et Linux et ajoute leurs fichiers au brouillon. Le script écrit ensuite `latest.json` et publie. Personne ne voit donc une version à moitié prête.

S'il s'arrête en route, il affiche la commande qui supprime le brouillon. Rien n'a été proposé aux utilisateurs.
