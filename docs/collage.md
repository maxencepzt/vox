# Le collage et les accès de macOS

## Coller dans n'importe quelle app

Les systèmes n'ont pas de fonction « écris ce texte dans l'app d'à côté ». Vox fait donc comme l'utilisateur : il met le texte dans le presse-papiers et simule ⌘ V, ou Ctrl V ailleurs. Tout est dans `target.rs`.

1. Attendre que les touches du raccourci soient relâchées, au plus une seconde. Sinon ⌘ V deviendrait un autre raccourci.
2. Garder le contenu actuel du presse-papiers, texte ou image.
3. Proposer le texte dicté et simuler le collage.
4. Remettre l'ancien contenu après 0,4 seconde. Plus tôt, une app lente collerait l'ancien.

### Savoir si le texte est vraiment arrivé

Sur macOS, Vox ne pose pas le texte dans le presse-papiers : il le **promet** (`promise.rs`). Le système ne le lui demande que si une app vient le lire, donc si elle colle. C'est ce signal qui ferme la petite fenêtre. Sans réponse en une seconde, aucun champ n'attendait de texte : il est copié pour de bon et la fenêtre reste ouverte.

On ne cherche pas à savoir s'il y a un champ avant de coller : beaucoup d'apps, comme les navigateurs, répondent mal à cette question.

La promesse porte aussi le type `org.nspasteboard.TransientType`, que les gestionnaires de presse-papiers ignorent par convention. Sans lui, leur lecture passerait pour un collage.

### Limites

- Windows et Linux ne disent pas si le texte a été pris. Vox suppose que oui.
- Sous Linux, le texte dicté reste dans le presse-papiers, car un terminal ignore Ctrl V.
- Un contenu autre que du texte ou une image, comme des fichiers copiés, n'est pas remis après le collage.

## Les deux accès

Seul macOS les demande (`permissions.rs` et `src/Permissions.svelte`) :

| Accès         | Pourquoi                        | Sans lui                                  |
| ------------- | ------------------------------- | ----------------------------------------- |
| Micro         | Enregistrer la voix.            | La dictée échoue avec « Aucun son reçu ». |
| Accessibilité | Simuler ⌘ V dans une autre app. | Le texte est copié, à coller soi-même.    |

À savoir avant de toucher à ce code :

- **L'accès au collage est lié à la signature de l'app.** Si elle change, macOS garde la case cochée mais refuse le collage. « Autoriser » efface donc l'ancien accord avec `tccutil reset` avant de reposer la question.
- **Le micro ne se demande qu'une fois.** Après un refus, il faut passer par les réglages de macOS, que Vox ouvre.
- Depuis macOS 27.3, la page s'appelle « Ignorer les protections système » et l'accès peut être limité à certaines apps. Vox repère ce cas et le dit (`forbidden`).
