# Le collage et les accès de macOS

## Coller dans n'importe quelle app

Les systèmes n'ont pas de fonction « écris ce texte dans l'app d'à côté ». Vox fait donc comme l'utilisateur : il met le texte dans le presse-papiers et simule ⌘ V, ou Ctrl V ailleurs. Tout est dans `target.rs`.

1. Attendre que les touches du raccourci soient relâchées, au plus une seconde. Sinon ⌘ V deviendrait un autre raccourci.
2. Garder le contenu actuel du presse-papiers, texte ou image.
3. Proposer le texte dicté et simuler le collage.
4. Remettre l'ancien contenu après 0,4 seconde. Plus tôt, une app lente collerait l'ancien.

### S'adapter à ce qui entoure le curseur

Un modèle écrit toujours une phrase entière, avec sa majuscule et son point. Au milieu d'une phrase, c'est faux. Sur macOS, `cursor.rs` lit donc au plus 200 caractères de chaque côté du curseur, avec l'accès déjà donné pour coller :

| Autour du curseur (`\|`) | Dicté             | Collé            |
| ------------------------ | ----------------- | ---------------- |
| `Je pense que\|`         | « Tu as raison. » | ` tu as raison.` |
| `On doit \|avant midi`   | « Relire. »       | `relire `        |
| Champ ou ligne vide      | « Tu as raison. » | `Tu as raison.`  |

- Ce texte ne sert qu'à la dictée en cours. Il n'est ni gardé, ni enregistré, ni envoyé.
- Une app qui ne répond pas, ou répond mal, reçoit le texte dicté tel quel. Chaque question attend 0,2 seconde au plus.
- Les apps Electron ne décrivent leurs champs que si on le leur demande (`AXManualAccessibility`). Vox le fait au début de la dictée, pour leur laisser le temps.
- Un mot du dictionnaire garde sa majuscule. Un prénom qui n'y est pas la perd s'il est dicté au milieu d'une phrase.

### Savoir si le texte est vraiment arrivé

Sur macOS, Vox ne pose pas le texte dans le presse-papiers : il le **promet** (`promise.rs`). Le système ne le lui demande que si une app vient le lire, donc si elle colle. C'est ce signal qui ferme la petite fenêtre. Sans réponse en une seconde, aucun champ n'attendait de texte : il est copié pour de bon et la fenêtre reste ouverte.

On ne cherche pas à savoir s'il y a un champ avant de coller : beaucoup d'apps, comme les navigateurs, répondent mal à cette question.

La promesse porte aussi le type `org.nspasteboard.TransientType`, que les gestionnaires de presse-papiers ignorent par convention. Sans lui, leur lecture passerait pour un collage.

### Limites

- Windows et Linux ne disent pas si le texte a été pris. Vox suppose que oui.
- L'adaptation au curseur n'existe que sur macOS.
- Sous Linux, le texte dicté reste dans le presse-papiers, car un terminal ignore Ctrl V.
- Un contenu autre que du texte ou une image, comme des fichiers copiés, n'est pas remis après le collage.

## Les deux accès

Seul macOS les demande (`permissions.rs` et `src/Permissions.svelte`) :

| Accès         | Pourquoi                             | Sans lui                                  |
| ------------- | ------------------------------------ | ----------------------------------------- |
| Micro         | Enregistrer la voix.                 | La dictée échoue avec « Aucun son reçu ». |
| Accessibilité | Simuler ⌘ V, lire autour du curseur. | Le texte est copié, à coller soi-même.    |

À savoir avant de toucher à ce code :

- **L'accès au collage est lié à la signature de l'app.** Si elle change, macOS garde la case cochée mais refuse le collage. « Autoriser » efface donc l'ancien accord avec `tccutil reset` avant de reposer la question.
- **Le micro ne se demande qu'une fois.** Après un refus, il faut passer par les réglages de macOS, que Vox ouvre.
- Depuis macOS 27.3, la page s'appelle « Ignorer les protections système » et l'accès peut être limité à certaines apps. Vox repère ce cas et le dit (`forbidden`).
