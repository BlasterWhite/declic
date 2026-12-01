# Déclic — charte graphique

Déclic est un lanceur rapide pour GNOME : on capture une zone de l'écran, on appuie sur Super+C, et Claude répond sur ce que montre la capture. Le nom joue sur deux sens : le déclic de l'obturateur quand on capture, et le déclic de la compréhension quand la réponse arrive.

La charte suit Adwaita (GNOME 50, libadwaita) : Déclic doit se fondre dans le bureau. Il se distingue par son logo et par trois couleurs, chacune avec un rôle : le violet pour l'action, le cyan pour l'information, le rose pour l'étincelle.

## Principes

1. **Se fondre dans GNOME.** Surfaces, rayons, typographie et icônes symboliques viennent d'Adwaita. On n'ajoute ni dégradé, ni ombre décorative, ni couleur en plus.
2. **La réponse d'abord.** Chaque réponse commence par une ligne de synthèse (style `summary`) : la réponse à la question, ou la cause de l'erreur. Le détail vient après.
3. **Tout au clavier.** Chaque action visible porte son raccourci (composant Keycap). Rien ne demande la souris.
4. **Une couleur = un rôle.** Violet (`accent`, `accent-bg`, `accent-tint`) : ce qu'on peut faire, la sélection. Cyan (`link`, `info-bg`) : ce qu'on apprend, les liens. Rose (`spark`) : le moment déclic, c'est-à-dire le curseur de streaming et la réponse courte. Un seul bouton violet plein par vue ; le reste de l'interface reste neutre.

## Voix et ton

Interface en français, tutoiement, phrases courtes. Les actions sont des verbes à l'infinitif, avec une majuscule initiale seulement (casse de phrase, comme GNOME).

| À faire | À éviter |
| --- | --- |
| « Répondre », « Corriger l'erreur », « Extraire le texte » | « RÉPONDRE », « Réponse », « Clique ici pour répondre » |
| « Pas d'image dans le presse-papier. Fais une capture, puis réessaie. » | « Oups ! Une erreur est survenue 😕 » |
| « Claude Code n'est pas connecté. Lance `claude login` dans un terminal. » | « Erreur d'authentification (code 401) » |
| « Copié » | « Le texte a été copié avec succès dans le presse-papier ! » |

Pas de point d'exclamation, pas d'emoji, pas de jargon interne (« fournisseur », « session ») dans l'interface.

## Couleurs

Toutes les couleurs sont des jetons à deux thèmes (`light`, `dark`), qui suivent le réglage clair/sombre de GNOME.

- **Surfaces** : `window-bg` pour la fenêtre, `view-bg` pour ce qu'on lit et écrit (champ, réponse), `card-bg` + `shadow-card` pour les cartes, `code-bg` pour le code.
- **Texte** : `fg` pour tout texte à lire ; `fg-dim` pour les sous-titres, raccourcis et métadonnées. Les deux tiennent 4,5:1 sur toutes les surfaces ci-dessus dans les deux thèmes.
- **Violet, l'action** : `accent-bg` + `accent-fg` pour le bouton suggéré ; `accent` pour le focus et l'icône de l'action sélectionnée ; `accent-tint` pour la ligne sélectionnée au clavier (texte en `fg`, jamais en `accent`).
- **Cyan, l'information** : `link` pour les liens et les icônes d'information ; `info-bg` pour les encadrés (précision demandée par Claude, presse-papier vide).
- **Rose, l'étincelle** : `spark` pour le curseur de streaming et l'icône de la réponse courte. Toujours graphique, jamais du texte.
- **États** : `success`, `warning`, `error` en texte ; `error-bg` pour le bandeau d'erreur.
- **Marque** : `brand-purple`, `brand-deep`, `brand-magenta`, `brand-pink`, `brand-cyan` servent au logo et aux grands aplats (couverture). Jamais pour du texte, sauf `brand-purple` via les jetons d'accent.

## Typographie

Adwaita Sans pour l'interface (repli : Inter, Cantarell), Adwaita Mono pour le code. Huit styles seulement : `title-1`, `title-2`, `summary`, `entry`, `heading`, `body`, `caption`, `caption-heading`, plus `code`. Le texte courant fait 15 px (11 pt GNOME).

## Espacement et formes

Grille de 4 px : `space-1` (4) à `space-8` (32). Rayons Adwaita : `radius-sm` (6 px) pour boutons, touches et lignes ; `radius-md` (12 px) pour cartes, code et bandeaux ; `radius-lg` (18 px) pour la fenêtre du menu ; `radius-pill` pour les pastilles.

## Le menu

- Fenêtre de 640 px de large, sans bordure de titre, centrée sur l'écran actif, rayon `radius-lg`, ombre `shadow-window`.
- De haut en bas : champ de saisie (avec la puce de capture), liste d'actions rapides, pied avec les raccourcis. Quand Claude répond, la liste laisse place à la réponse et la fenêtre s'agrandit vers le bas, jusqu'à 70 % de la hauteur de l'écran, puis défile.
- Une ligne d'action fait 48 px de haut (`space-2` en vertical, `space-3` en horizontal).

## Iconographie

Icônes symboliques Adwaita en 16 px, couleur `fg-dim` (ou `accent` sur la ligne sélectionnée) : `edit-copy-symbolic`, `dialog-error-symbolic`, `view-reveal-symbolic`, `accessories-dictionary-symbolic`, `edit-find-replace-symbolic`… Pas d'icônes en couleur dans l'interface : la seule icône en couleur est celle de l'application.

## Logo

Le logo réunit les quatre coins d'une sélection de capture et une étincelle à quatre branches : on cadre, puis ça fait déclic.

- `declic-icon.svg` : icône d'application GNOME (128 px), face `brand-purple`, tranche `brand-deep`, coins `brand-cyan`, étincelle `brand-pink`.
- `declic-mark.svg` : marque pour fond clair, coins `brand-purple` et étincelle `brand-magenta`.
- `declic-mark-dark.svg` : marque pour fond sombre, coins `brand-cyan` et étincelle `brand-pink`.
- `declic-symbolic.svg` : version 16 px pour la barre du haut, une seule couleur, recolorée par GTK.
- `declic-wordmark.svg` : marque pour fond clair + « Déclic » en Adwaita Sans ExtraBold.

Zone de protection : un quart de la hauteur de la marque tout autour. Taille minimale : 16 px (version symbolique), 32 px (icône). Ne pas échanger les couleurs (les coins restent violet ou cyan, l'étincelle reste rose), ne pas recolorer hors des jetons de marque, ne pas ajouter d'ombre ni de dégradé, ne pas séparer l'étincelle des coins.

## Composants

Button, Keycap, ActionRow, CaptureChip, QuickMenu, Answer, CodeBlock et Banner : chacun a sa fiche avec un aperçu dans les deux thèmes. Les classes CSS sont dans `components/bundle.css` (préfixe `dc-`) ; elles servent de référence visuelle pour l'implémentation GTK4 + libadwaita, pas de code à livrer.
