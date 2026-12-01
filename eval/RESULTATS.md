# Évaluation gtk4cmark / mdstream — 1er décembre 2026

Objectif : choisir le rendu Markdown du MVP et décider entre contribuer à gtk4cmark, construire par-dessus mdstream ou partir de zéro.

## Ce qui a été testé

- `gtk4cmark` 0.0.4 (crates.io ; il n'existe pas de crate `gtk4_commonmark`) et `mdstream` 0.3.0.
- Corpus : 10 vraies réponses de Sonnet avec leur découpage réel en fragments (`corpus/*.jsonl`, enregistrées par `poc.py --record`) : erreurs Python, Rust et SQL, QCM, maths, LaTeX, tableau, interface, résumé, et une longue explication de code (7 Ko).
- `cargo run --release --bin replay` : coût d'analyse par fragment, sans GTK.
- `cargo run --release --features gtk --bin gtk_view -- <échantillon> --mode reparse|rebuild|mdstream [--repeat N] [--png f.png] [--quit]` : rejeu au rythme réel dans une fenêtre GTK4, avec capture PNG du rendu final.

## Mesures

Le flux réel apporte environ 16 octets toutes les 40 ms (médiane ; p10 : 34 ms). Une mise à jour doit donc rester bien en dessous de 40 ms, et de préférence sous 4 ms pour ne pas retarder une image à 60 Hz.

**Analyse seule, max par fragment**

| Taille | Tout ré-analyser (`markdown`, le parseur de gtk4cmark) | Tout ré-analyser (pulldown-cmark) | mdstream + bloc en cours |
| --- | --- | --- | --- |
| 7 Ko (réel) | 0,54 ms | 0,01 ms | 0,21 ms |
| 29 Ko (×4) | 3,0 ms | 0,04 ms | 0,21 ms |
| 115 Ko (×16) | 15 ms | 0,17 ms | 0,25 ms |

**GTK, mise à jour complète (analyse + widgets), rythme réel**

| Mode | 7 Ko : moy / p99 / max | 29 Ko : moy / p99 / max |
| --- | --- | --- |
| `reparse` : un `MarkdownView`, `set_markdown(tout le texte)` | 2,2 / 3,9 / 34 ms | 4,9 / 9,8 / 21 ms |
| `mdstream` : un `MarkdownView` par bloc | 1,0 / 2,1 / 21 ms | 1,0 / 7,1 / 21 ms |
| `rebuild` : nouveau widget à chaque fragment | 12,4 / 24 / 31 ms | non mesuré |

Les comptes d'images ratées ne sont pas fiables : GTK ne redessine que si la partie visible change. Le pic à environ 20 ms existe dans les deux modes : c'est sans doute la création du premier GtkSourceView (chargement du langage).

## Constats

**mdstream**
- Coût constant quelle que soit la longueur, puisque seul le bloc en cours est ré-analysé.
- Sur les 10 réponses, le découpage en blocs donne exactement la même structure que l'analyse du document entier.
- Il ferme provisoirement la syntaxe inachevée du bloc en cours (`**gra` → `**gra**`), ce qui évite d'afficher des `**` qui clignotent. Ça s'est produit 287 fois sur la longue réponse.
- Il indique le type de chaque bloc (`CodeFence`, `Table`, `List`…) et son texte brut. Déclic peut donc traiter lui-même les blocs de code (bouton Copier, Alt+1… pour F13) sans modifier le moteur de rendu.
- Défaut sans conséquence : la ligne vide après un bloc de code ou un titre disparaît du texte des blocs. Ça ne change pas le rendu, puisque les blocs sont rendus séparément.

**gtk4cmark** (environ 1 000 lignes, licence MIT, un seul auteur, version 0.0.4)
- Prend en charge les paragraphes, titres, listes, code (GtkSourceView), tableaux (GtkGrid) et filets horizontaux, ainsi que gras, italique, code en ligne, liens et texte barré.
- Ne prend pas en charge : les citations, aplaties en paragraphes ; le LaTeX, affiché brut avec ses `$` ; les images ; les listes de tâches.
- Les blocs de code sont mal rendus. Dans les captures, un bloc de 60 lignes s'affiche dans une zone d'environ 3 lignes avec une barre de défilement (`captures/09-*.png`). Le thème est fixé à `classic-dark` (il ignore le thème clair) et il n'y a ni bouton Copier ni accès aux blocs depuis l'extérieur.
- Aucune feuille de style fournie : le nom du langage s'affiche en texte brut au-dessus du code, et les tableaux n'ont ni bordures ni en-tête distinct (`captures/05-tableau.png`).
- Interface « texte complet » uniquement : `set_markdown(String)`, sans `append`. Le texte entier est ré-analysé à chaque appel, mais les widgets sont réutilisés, ce qui rend `reparse` 6 fois plus rapide que `rebuild`.
- Bug lu dans le code, non observé dans le corpus : si un bloc au milieu du document change de type, son nouveau widget est ajouté à la fin de la vue.

## Recommandation

**Construire par-dessus mdstream, en gardant gtk4cmark comme moteur de rendu des blocs pour le MVP.** Ne pas contribuer à gtk4cmark pour l'instant.

1. **Rendu provisoire du MVP** : mdstream découpe le flux, et chaque bloc reçoit un `MarkdownView` de gtk4cmark, figé une fois le bloc terminé. C'est le mode `mdstream` de `src/gtk_view.rs` (`Renderer::apply`, environ 30 lignes). Ce n'est pas plus compliqué que de tout ré-analyser, le coût reste plat, la syntaxe inachevée est réparée, et Déclic garde la main sur chaque bloc. Le tout derrière une petite interface `ResponseView { append(fragment), finish(), clear() }`.
2. **Blocs de code rendus par Déclic dès le MVP** (type `CodeFence` donné par mdstream) : un GtkSourceView 5 qui affiche tout le code, suit le thème clair/sombre et a un bouton Copier. C'est indispensable pour F13 et cela contourne les trois défauts de gtk4cmark sur le code. Environ 100 lignes.
3. **Feuille de style CSS de Déclic** pour les classes `cmark-*` (tableaux, langage, espacement des listes). Pas besoin de modifier la crate.
4. **Bibliothèque `declic-markdown` plus tard**, quand le reste de gtk4cmark posera problème (citations, LaTeX, ordre des blocs). Elle reprendrait le code des blocs de gtk4cmark (MIT) piloté par mdstream. On pourra alors proposer en amont les petits correctifs (hauteur du code, thème, ordre des blocs).

Partir de zéro n'est pas justifié : mdstream règle déjà la partie difficile (découpage du flux, syntaxe inachevée) et gtk4cmark fournit des widgets de bloc utilisables.
