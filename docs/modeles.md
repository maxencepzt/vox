# Les modèles et les fichiers

## Les moteurs

`engine.rs` sait lancer trois familles de modèles, avec la bibliothèque `transcribe-rs` :

| Famille  | Format      | Particularité                                                                         |
| -------- | ----------- | ------------------------------------------------------------------------------------- |
| Parakeet | ONNX        | Le plus rapide. Donne le moment de chaque phrase.                                     |
| Cohere   | ONNX        | Le plus précis. Sans repère de temps : Vox le répartit selon la longueur des phrases. |
| Whisper  | whisper.cpp | Le plus de langues. Seul format importable par l'utilisateur.                         |

## Le téléchargement

Le catalogue est dans `models.rs`. Chaque fichier est décrit par son dépôt Hugging Face, une révision figée, sa taille et son empreinte SHA-256. Le fichier reçu est donc toujours celui qui a été testé.

1. Tout arrive dans un dossier `<modèle>.part`. Une coupure ne perd rien : le téléchargement reprend où il en était.
2. La taille et l'empreinte de chaque fichier sont vérifiées. Un fichier abîmé est supprimé.
3. Le dossier est renommé à la fin. Un modèle visible dans la liste est donc toujours complet.

La suppression suit la même idée : renommer d'abord, effacer ensuite. Ce qui reste est balayé au démarrage suivant.

Un fichier `.bin` de whisper.cpp peut aussi s'importer. Vox vérifie ses premiers octets, puis le copie dans son dossier.

### Ajouter un modèle

1. Ajoute une entrée à `CATALOG` dans `src-tauri/src/models.rs`. L'empreinte et la taille sont sur la page du fichier, chez Hugging Face. La révision est l'identifiant du commit, jamais `main`.
2. Ajoute la carte dans `CATALOG` de `src/lib/models.svelte.ts`, avec le même identifiant et la même taille. Les notes de précision et de vitesse sont des estimations, pour comparer les modèles entre eux.
3. Pour une nouvelle famille, ajoute une variante à `Kind` et son chargement dans `engine.rs`.
4. Télécharge-le depuis l'app et dicte une phrase avant d'ouvrir la PR.

## Transcrire un fichier

`files.rs` traite les fichiers un par un, sur son propre fil. `media.rs` lit l'audio, y compris celui d'une vidéo.

- Le fichier est découpé aux silences, comme une dictée. Entre deux morceaux, le modèle est libéré un instant pour laisser passer une dictée.
- Retirer un fichier de la liste arrête sa transcription au morceau suivant.
- Si Vox se ferme en route, le fichier est marqué « Interrompu à la fermeture de Vox » au démarrage suivant.
- Le résultat s'exporte en texte ou en sous-titres `.srt`.

Le format Opus n'est pas lu.
