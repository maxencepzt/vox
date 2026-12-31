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

## La relecture

« Spokenly Cleanup 1 », par Spokenly, ne sert pas à dicter : il relit le texte des autres modèles. C'est un Qwen3 de 0,6 milliard de paramètres, sous licence Apache 2.0. Vox le télécharge depuis le dépôt de Spokenly, avec sa licence et sa notice. Il est éteint tant que l'utilisateur ne l'a pas téléchargé.

`cleanup.rs` le lance avec candle, une bibliothèque Rust, sur le processeur. Il lui donne le texte dicté et la phrase autour du curseur, dans le format qu'il a appris :

```
before: Je pense que
text: Euh, tu as raison.
out:
```

Il répond `tu as raison.`. À savoir avant d'y toucher :

- **Seulement cinq langues** : français, anglais, allemand, espagnol, russe. Dans les autres, il change des mots (« L'hai visto » devenait « L'hai vuvo »). `text::language` les reconnaît, et une langue inconnue n'est pas relue.
- **L'invite d'un terminal** (`~/vox ❯`) ne lui est pas donnée : il la prend pour un début de phrase.
- **2 Go de mémoire** : candle garde plusieurs copies des poids. Le modèle se charge donc pendant que l'utilisateur parle, et il est libéré à la fin de chaque dictée.
- **Jamais au prix de la dictée** : modèle absent, erreur, texte de plus de 400 mots environ ou réponse trop longue, c'est le texte d'origine qui est collé.
- Il peut se tromper sur une correction parlée : « Non pas mardi, enfin mercredi » perd « mardi ». Le texte d'origine reste donc dans l'historique dès qu'il a changé quelque chose.

Le test avec le vrai modèle se lance à la main : `VOX_TEST_CLEANUP=chemin/du/fichier.gguf cargo test --release cleanup -- --ignored`.

## Transcrire un fichier

`files.rs` traite les fichiers un par un, sur son propre fil. `media.rs` lit l'audio, y compris celui d'une vidéo.

- Le fichier est découpé aux silences, comme une dictée. Entre deux morceaux, le modèle est libéré un instant pour laisser passer une dictée.
- Retirer un fichier de la liste arrête sa transcription au morceau suivant.
- Si Vox se ferme en route, le fichier est marqué « Interrompu à la fermeture de Vox » au démarrage suivant.
- Le résultat s'exporte en texte ou en sous-titres `.srt`.

Le format Opus n'est pas lu.
