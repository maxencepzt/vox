# La dictée

Tout passe par un seul fil, dans `dictation.rs`, qui possède le micro et le presse-papiers. Les autres parties de l'app ne lui parlent qu'avec des ordres (`Order`) : appui, relâchement, bouton, copie, fermeture de la fenêtre. Deux dictées ne peuvent donc pas se chevaucher.

## Le raccourci

- `shortcut.rs` enregistre un raccourci classique, comme ⌥ Espace.
- `modifiers.rs` (macOS) gère un raccourci fait seulement de ⌃ ⌥ ⇧ ⌘, que le système refuse d'enregistrer. Il relit l'état du clavier 40 fois par seconde. Si une autre touche arrive dans la première seconde, c'était le raccourci d'une autre app : la dictée est annulée.

Deux gestes marchent sans rien régler :

| Geste                        | Résultat                                            |
| ---------------------------- | --------------------------------------------------- |
| Appui court (moins de 0,4 s) | L'écoute reste ouverte, un deuxième appui la finit. |
| Appui long                   | Relâcher finit la dictée.                           |

Le réglage « Basculer » coupe le deuxième geste.

## Du micro au texte

1. **Enregistrement (`audio.rs`)** : le son est ramené en mono, puis à 16 kHz, le format des modèles. Il reste en mémoire et n'est jamais écrit sur le disque. Une dictée s'arrête seule après 15 minutes.
2. **Chargement** : le modèle se charge pendant que l'utilisateur parle. Un seul reste en mémoire (`engine.rs`), car deux gros modèles ne tiennent pas partout.
3. **Transcription** : un long enregistrement est coupé aux silences, en morceaux de 28 secondes au plus. Au-delà, les modèles perdent le fil.
4. **Répétitions (`text.rs`)** : un modèle peut boucler et écrire vingt fois la même phrase. Une suite de mots est vue comme une boucle à partir de 6 répétitions pour un mot, 4 pour deux mots, 3 au-delà. « Très très très bien » n'est donc pas touché. Le texte brut reste consultable dans l'historique.
5. **Dictionnaire (`dictionary.rs`)** : d'abord les mots à bien écrire, avec une tolérance (« spoken lit » devient « Spokenly »), puis les remplacements exacts. Un mot de moins de 6 lettres doit tomber juste, sinon il ressemblerait à trop d'autres.
6. **Relecture (`cleanup.rs`)**, si l'utilisateur l'a activée : un petit modèle de langue enlève les hésitations et finit la ponctuation (voir [modeles.md](modeles.md)).
7. **Ponctuation (`text.rs`)** : Parakeet connaît 25 langues et suit leur usage, jusqu'au « ¿ » espagnol. Une seule exception mesurée, le français, où il colle tout à l'anglaise : `? ! : ;` y reçoivent donc une espace insécable. Partout, « ... » devient « … ». La langue vient des mots du texte, car le modèle suit la langue parlée, pas les réglages. Ceux-ci ne tranchent que les phrases trop courtes.
8. **Curseur (`cursor.rs`)** : le texte s'adapte à ce qui l'entoure dans l'autre app (voir [collage.md](collage.md)). Avec la relecture, le modèle s'en charge, et il ne reste que les espaces à ajouter.
9. **Arrivée** : le texte est collé, puis enregistré. L'historique garde la phrase telle que dictée, sans l'adaptation au curseur.

Une dictée de moins de 0,3 seconde est ignorée : c'est un geste involontaire.

## Le texte en direct

Le réglage « Texte en direct », éteint par défaut, écrit les mots dans la petite fenêtre pendant que l'utilisateur parle. **Il ne sert qu'à l'affichage** : à la fin, tout l'enregistrement est transcrit comme d'habitude, et c'est ce texte qui est collé, une seule fois.

`live.rs` tourne sur son propre fil, à côté de la dictée. Après chaque repos de 0,3 seconde, il transcrit la phrase en cours et envoie l'événement `heard`.

- **Un mot s'affiche quand deux passes de suite l'ont entendu.** Parakeet invente la fin d'une phrase coupée : « dans Photoshop, une page de photos » avant d'entendre « une claire et une sombre ». Le texte a donc un peu de retard, mais il ne recule jamais. Le repos de 0,3 seconde est un compromis mesuré : à 0,5 le retard augmente de moitié, à 0,2 des mots faux s'affichent.
- **Une phrase est figée à la première pause** de 0,4 seconde, ou après 12 secondes sans pause. Une passe reste ainsi courte. Une coupure sans pause peut laisser un point ou une majuscule de trop, à l'écran seulement.
- **La dictée passe toujours avant.** Le direct ne charge aucun modèle et n'attend jamais son tour (`engine_if_free`). Le retard pris pendant qu'un fichier se transcrit se rattrape en passes de 13 secondes de son au plus. À la fin, le direct s'arrête, et le collage attend au plus la passe en cours : 0,28 seconde mesurée sur un M4 Pro.
- **Parakeet seulement.** Cohere met jusqu'à 1,9 seconde par passe, autant de retard pour le collage. Whisper n'a pas été mesuré.
- Les lecteurs d'écran ignorent ce texte : lu à voix haute, il entrerait dans le micro.

Le test avec le vrai modèle rejoue un enregistrement comme s'il était dicté. La commande est au-dessus du test, dans `live.rs`.

## La petite fenêtre

`overlay.rs` gère la fenêtre, `src/overlay/` son contenu. Elle existe dès le lancement et reste cachée entre deux dictées, pour apparaître tout de suite.

- Elle ne prend jamais le clavier, sinon le texte se collerait dans Vox.
- Sur macOS, elle devient un panneau (`NSPanel`), seul moyen de passer au-dessus d'une app en plein écran.
- macOS peut la détacher de certains bureaux, et elle ne s'y affiche alors plus. `join_all_spaces` vide donc son réglage de bureaux quand elle se cache et le remet juste avant de l'afficher : c'est ce changement qui la replace partout, réécrire la même valeur ne fait rien.
- Les clics la traversent, sauf quand elle montre un bouton ou un texte à glisser.
- Rust envoie l'événement `dictation` avec l'état (`listening`, `transcribing`, `done`, `loop`, `error`) et la forme choisie : panneau, encoche, Dynamic Island ou capsule. `level` donne le volume, environ 16 fois par seconde. `heard` donne le texte en direct, s'il est activé : trois lignes au plus, les derniers mots restent visibles.

Quand le texte est collé, elle se ferme aussitôt. Sans champ où coller, elle reste et le texte se glisse à la souris.

## Quand ça échoue

Chaque échec montre un message, une piste et un bouton vers l'écran utile : aucun modèle, micro coupé ou débranché, rien entendu, transcription impossible. Si le micro se débranche en route, ce qui a été dit avant est quand même transcrit.
