# L'interface

Svelte 5, sans bibliothèque de composants. `src/App.svelte` contient la barre latérale et choisit l'écran, chaque écran est un fichier de `src/screens/`.

## Où vit l'état

Les fichiers `*.svelte.ts` de `src/lib/` gardent ce que plusieurs écrans partagent :

| Fichier               | Rôle                                                                                                  |
| --------------------- | ----------------------------------------------------------------------------------------------------- |
| `settings.svelte.ts`  | Les réglages. `change()` les applique tout de suite et revient en arrière si l'enregistrement échoue. |
| `models.svelte.ts`    | Le catalogue, les modèles installés et les téléchargements en cours.                                  |
| `dictation.svelte.ts` | Dit si une dictée est en cours.                                                                       |
| `toast.svelte.ts`     | Le message en bas de la fenêtre. `attempt(…)` y montre l'erreur d'une commande.                       |
| `theme.svelte.ts`     | Clair ou sombre. Suit le système jusqu'au premier choix.                                              |

Un écran se recharge quand Rust émet l'événement qui le concerne, comme `phrases` ou `files`.

## Le style

- **Couleurs** : vert sapin, rose et blanc. Le thème sombre est un gris neutre, jamais brun. Tout passe par les variables de `src/app.css`, définies pour les deux thèmes. N'écris pas de couleur en dur dans un écran.
- **Relief** : une seule lumière, qui vient d'en haut. `--shadow` pour une carte, `--shadow-small` pour un bouton, `--well` pour un creux. Pas de reflet ni de trait décoratif.
- **Classes communes** : `.card`, `.well`, `.btn`, `.segments`, `.switch`, `.field` et `.glow` (carte rose dont la lumière suit la souris). Utilise-les avant d'écrire du CSS.
- **Police** : Host Grotesk, embarquée dans l'app.
- **Icônes** : un tracé par icône dans `src/lib/Icon.svelte`. Les apps et les modèles gardent leur vrai logo.
- **Graphiques** : les barres verticales partent toujours du bas, les barres horizontales sont arrondies des deux côtés. Leur valeur est écrite.
- **Tes apps** : l'accueil montre les cinq premières. La ligne « autres apps » se déplie, et chaque app ouvre ses phrases dans l'historique. `computeStats` donne toutes les barres à la même échelle.
- **Accessibilité** : tout se fait au clavier, le focus se voit, une information ne passe jamais par la couleur seule, et les animations respectent `prefers-reduced-motion`.

## La petite fenêtre

`src/overlay/Pill.svelte` dessine les trois formes. Il sert aussi aux aperçus des réglages, avec d'autres paramètres. La fenêtre est transparente, mais le système ne floute pas ce qu'il y a derrière : garde un fond presque opaque pour que le texte reste lisible.
