# Cahier des charges — Déclic

Dec 1, 2026 · @M

## Contexte et objectifs

Déclic est un lanceur rapide pour le bureau Linux : je fais une capture d'écran, j'appuie sur un raccourci, et Claude me répond sur ce que montre la capture, en moins de 2 secondes avant le début de la réponse.

**Problème.** Aujourd'hui, demander à Claude « c'est quoi cette erreur ? » ou « quelle est la réponse à cette question ? » demande 5 à 6 gestes : capturer, ouvrir le navigateur, trouver claude.ai, coller, écrire la consigne, attendre. L'extension Moodle résolvait un cas précis ; il faut un outil qui marche sur n'importe quelle fenêtre (terminal, IDE, PDF, page web, quiz).

**Vision.** Un menu flottant au clavier, dans l'esprit de rofi mais propre à l'application, qui prend la dernière capture du presse-papier comme contexte et lance une consigne par défaut intelligente : une question reçoit une réponse, une erreur reçoit un diagnostic et un correctif.

**Objectifs mesurables (v1)**

| Objectif | Cible |
| --- | --- |
| Raccourci → menu affiché | < 150 ms (application résidente) |
| Entrée → premier mot de réponse affiché | < 2 s avec Sonnet |
| Gestes pour une question simple | 2 (capture + raccourci, puis Entrée) |
| Types de contenu reconnus par la consigne par défaut | question, erreur, code, texte/document, interface |
| Utilisable sans clé API | oui, via l'abonnement Pro (voir Accès à Claude) |

## Périmètre

La v1 vise un seul poste : Linux Fedora sous Wayland, un utilisateur, une capture à la fois ; tout le reste est repoussé.

**Dans la v1**

- Lecture de l'image présente dans le presse-papier à l'ouverture du menu (quel que soit l'outil de capture : GNOME, Spectacle, Flameshot, grim).
- Menu flottant au clavier : champ de saisie, aperçu de la capture, liste d'actions rapides filtrable.
- Consigne par défaut adaptative (question, erreur, code, texte, interface).
- Ajout de contexte avant l'envoi : texte libre, texte du presse-papier, une deuxième capture.
- Réponse en direct (streaming) en Markdown, avec blocs de code copiables.
- Questions de suivi dans la même conversation.
- Deux modes d'accès à Claude : CLI Claude Code (abonnement Pro) ou clé API.
- Historique local des 50 dernières conversations.

**Hors périmètre v1**

- Windows et macOS (l'architecture ne doit pas les empêcher).
- Capture d'écran intégrée à l'application (on s'appuie sur l'outil du système).
- Action automatique sur l'écran (cliquer, remplir un formulaire, cocher une réponse).
- Synchronisation avec claude.ai ou partage de conversations.
- Reconnaissance vocale.
- Publication open source : usage personnel d'abord.

## Parcours utilisateur

Le cas nominal tient en trois gestes : capturer une zone, appuyer sur le raccourci, valider avec Entrée.

&#91;embedded content: parcours utilisateur · 6 étapes, 1 boucle de suivi\]

La boucle entre la réponse et la consigne couvre deux cas : une question de suivi de l'utilisateur, ou une précision demandée par Claude (F15, F16). Échap ferme le menu à n'importe quelle étape.

## Exigences fonctionnelles

23 exigences, dont 17 obligatoires pour la v1 ; « Doit » = bloquant pour livrer, « Devrait » = v1 si le temps le permet.

| ID | Exigence | Priorité |
| --- | --- | --- |
| **Ouverture et capture** |  |  |
| F1 | Un raccourci global (Super+C) ouvre le menu, centré sur l'écran actif, au premier plan, avec le focus clavier. | Doit |
| F2 | À l'ouverture, l'image du presse-papier (PNG/JPEG) est jointe automatiquement et affichée en miniature. | Doit |
| F3 | Si le presse-papier contient du texte et pas d'image, ce texte devient le contexte. | Doit |
| F4 | Une image déjà utilisée (même empreinte) est signalée « déjà envoyée » pour éviter de reposer une vieille capture par erreur. | Devrait |
| F5 | Mode « capture puis menu » : un second raccourci lance l'outil de capture de zone, puis ouvre le menu. | Devrait |
| **Menu et contexte** |  |  |
| F6 | Le champ de saisie est vide par défaut : Entrée envoie la consigne par défaut. | Doit |
| F7 | Taper du texte filtre les actions rapides ; Entrée sur une action l'exécute ; Tab ajoute le texte tapé comme précision à la consigne. | Doit |
| F8 | Ajout de contexte avant envoi : texte libre multi-ligne (Maj+Entrée), texte du presse-papier (Ctrl+V), seconde image (glisser-déposer ou Ctrl+V). | Doit |
| F9 | Échap ferme le menu sans rien envoyer ; pendant une réponse, Échap l'interrompt et la conversation continue (un second Échap ferme le menu). | Doit |
| F10 | Toutes les actions sont faisables au clavier, sans souris. | Doit |
| **Réponse** |  |  |
| F11 | La réponse s'affiche en direct dans la même fenêtre, qui s'agrandit vers le bas. | Doit |
| F12 | Rendu Markdown : titres, listes, tableaux, code avec coloration, formules LaTeX. | Doit |
| F13 | Ctrl+C copie la réponse entière ; chaque bloc de code a un bouton Copier et un raccourci (Alt+1, Alt+2…). | Doit |
| F14 | La réponse commence par une ligne de synthèse (la réponse ou la cause de l'erreur), le détail vient ensuite. | Doit |
| **Suivi et historique** |  |  |
| F15 | Après la réponse, le champ reste actif pour une question de suivi dans la même conversation. | Doit |
| F16 | Claude peut demander une précision (ex. « quel langage ? ») ; la question apparaît et le champ attend la réponse. | Doit |
| F17 | Historique local consultable (Ctrl+H) : miniature, première ligne, date ; rouvrir une conversation la reprend. | Devrait |
| F18 | « Ouvrir dans claude.ai » (Ctrl+O) : copie la capture (ou, sans capture, la question) et ouvre claude.ai pour continuer dans le navigateur. Le presse-papier ne tient qu'un élément : la consigne n'est pas copiée avec la capture. | Devrait |
| **Réglages** |  |  |
| F19 | Choix du mode d'accès (CLI Claude Code ou clé API) et du modèle (Haiku, Sonnet, Opus). | Doit |
| F20 | Consigne par défaut et actions rapides modifiables dans un fichier de configuration (TOML). | Doit |
| F21 | Langue de réponse : celle de la capture par défaut, ou forcée (français). | Devrait |
| F22 | Icône dans la zone de notification : ouvrir, réglages, quitter. | Devrait |
| F23 | Mode réponse très courte : Ctrl+Entrée (ou l'action « Réponse courte ») renvoie seulement la réponse (lettre du QCM, valeur, commande), sans explication. | Doit |

## Consigne par défaut et actions rapides

La consigne par défaut fait identifier à Claude le type de contenu, puis adapter sa réponse ; elle est envoyée comme consigne système, et le texte tapé par l'utilisateur s'y ajoute comme précision.

```markdown
Tu reçois une capture d'écran (et parfois du texte en plus) prise par un développeur / étudiant ingénieur.
Identifie d'abord ce que montre la capture, puis réponds selon le cas :

- QUESTION (quiz, exercice, question écrite) : donne la réponse d'abord, puis une explication courte du raisonnement.
  Pour un QCM, cite la lettre et le texte de l'option.
- ERREUR (stack trace, message de compilation, log, boîte de dialogue) : donne la cause probable en une phrase,
  puis le correctif concret (commande ou code), puis comment vérifier.
- CODE (sans erreur visible) : explique ce qu'il fait, signale les bugs évidents.
- TEXTE / DOCUMENT : résume en 3 points maximum.
- INTERFACE (réglages, application) : explique quoi faire, étape par étape.
- AUTRE : décris brièvement et demande ce que l'utilisateur veut.

Règles :
- Première ligne = la réponse ou la cause, sans préambule.
- Si le texte de la capture est illisible ou coupé, dis-le et demande une capture plus large.
- S'il manque une info indispensable (langage, version, OS), pose UNE question au lieu de deviner.
- Réponds dans la langue de la capture, sauf réglage contraire.
- Contexte machine : Linux Fedora, shell bash/zsh.
```

**Actions rapides proposées (filtrables dans le menu)**

| Action | Consigne ajoutée |
| --- | --- |
| Répondre (défaut) | la consigne ci-dessus, sans ajout |
| Expliquer simplement | explique comme à un débutant, avec une analogie |
| Corriger l'erreur | donne uniquement le correctif, prêt à copier |
| Extraire le texte | recopie le texte de l'image tel quel, sans commentaire |
| Traduire | traduis en français (ou en anglais si déjà en français) |
| Résumer | 3 points maximum |
| Code → commenter | réécris le code avec des commentaires |
| Tableau → CSV | convertis le tableau de l'image en CSV |
| Réponse courte (Ctrl+Entrée) | réponds en une ligne maximum, sans explication (ex. « B. Réseau ») |

Chaque action est une entrée du fichier de configuration (nom, raccourci, consigne, modèle optionnel) : en ajouter une ne demande pas de recompiler.

## Accès à Claude

L'abonnement Pro n'inclut pas de clé API ([support Claude](https://support.claude.com/en/articles/9876003-i-subscribe-to-claude-pro-why-do-i-have-to-pay-separately-for-api-usage-on-console)) : la v1 passe donc par la CLI officielle Claude Code connectée au compte Pro, derrière une interface « fournisseur » qui permet de basculer vers une clé API sans toucher au reste.

|  | A. CLI Claude Code (Pro) | B. Clé API | C. Ouvrir dans claude.ai |
| --- | --- | --- | --- |
| Coût | inclus dans l'abonnement | paiement à l'usage (\~0,5 centime par question avec Sonnet 5.5) | inclus |
| Comment | l'appli lance `claude -p` en sous-processus | appel direct à l'API Messages | copie capture + consigne, ouvre le navigateur |
| Streaming | oui (`--output-format stream-json`) | oui (SSE) | non applicable |
| Suivi de conversation | le même processus reçoit les messages suivants sur son entrée standard | historique des messages renvoyé | dans claude.ai |
| Image | bloc image en base64 envoyé sur l'entrée standard (`--input-format stream-json`) | bloc image en base64 | collée à la main |
| Latence | premier mot en \~0,7 à 0,9 s avec Sonnet (CLI lancée dès l'ouverture du menu, jalon 2) | la plus faible | manuelle |
| Rôle en v1 | mode par défaut | option dans les réglages | secours (F18) |

**Règles d'usage à respecter (mode A)**

- L'application lance uniquement le binaire officiel `claude`, connecté par `claude login`. Elle ne lit, ne copie et ne réutilise jamais le jeton OAuth : Anthropic réserve ces jetons à Claude Code et claude.ai et interdit de les utiliser dans un autre outil ([conditions Claude Code](https://code.claude.com/docs/en/legal-and-compliance)).
- Usage personnel uniquement : les mêmes conditions interdisent à un développeur tiers de faire passer les requêtes de ses utilisateurs par leur abonnement. Déclic reste un outil personnel : pas de publication en v1.
- Connecté avec un forfait Claude, `claude -p` consomme les limites d'usage de l'abonnement ([support Claude](https://support.claude.com/en/articles/15036540-use-the-claude-agent-sdk-with-your-claude-plan)) : un usage intensif peut entamer le quota partagé avec claude.ai.
- Pas d'automatisation de l'interface web claude.ai (pas de scraping, pas de faux navigateur).

**Appel type en mode A**

```bash
claude -p --input-format stream-json --output-format stream-json --verbose \
  --include-partial-messages --model sonnet --tools "" \
  --system-prompt "$CONSIGNE" --strict-mcp-config --disable-slash-commands \
  < message.jsonl
```

`message.jsonl` contient un seul message utilisateur : un bloc `image` (PNG en base64) suivi d'un bloc `text` (la précision tapée). Claude reçoit l'image directement, sans appel d'outil. Le jalon 0 a mesuré le premier mot à \~1,1–1,6 s avec Sonnet, contre \~4,4–4,8 s quand l'image passe par un fichier que Claude lit avec l'outil `Read` (un aller-retour de plus avec le modèle). Ce second mode, prévu au départ, est abandonné. L'appel de référence est `build_command` dans `poc/poc.py`.

Le processus reste ouvert tant que le menu l'est. Chaque question de suivi est une nouvelle ligne JSON sur son entrée standard (F15, F16), et la CLI garde le contexte entre les tours, sans `--resume` ni session enregistrée sur disque. Échap envoie la requête de contrôle `interrupt` : le tour s'arrête et la conversation continue. Le processus est lancé dès l'ouverture du menu, sans rien envoyer à Claude avant Entrée, ce qui fait gagner le temps de démarrage de la CLI : premier mot en \~0,7 s avec Sonnet, contre \~1,1 s. Le répertoire de travail est un dossier temporaire vide, pour que Claude Code ne lise pas un projet par erreur.

**Décisions.** Le mode A reste le mode par défaut, même si la latence mesurée au jalon 0 dépasse 4 s. Le mode `--bare` de Claude Code est écarté : il accélère le démarrage en ne chargeant ni hooks, ni skills, ni serveurs MCP, ni CLAUDE.md, mais il n'utilise pas la connexion par abonnement et exige une clé API ([doc headless](https://code.claude.com/docs/en/headless)). Pour garder un démarrage léger sans lui, Déclic lance `claude -p` depuis un dossier temporaire vide, ne lui donne aucun outil (`--tools ""`), désactive les serveurs MCP (`--strict-mcp-config`) et suppose une config `~/.claude` sans serveurs MCP superflus.

## Exigences non fonctionnelles

La contrainte qui pèse le plus est Wayland : une application ne peut pas y capter un raccourci global ni s'afficher par-dessus tout comme sous X11, ce qui impose un processus résident et un raccourci déclaré côté système.

| Domaine | Exigence |
| --- | --- |
| Performance | Processus résident (démarré à la session) ; fenêtre pré-créée et cachée ; ouverture < 150 ms ; mémoire au repos < 80 Mo. |
| Plateforme | Cible : Fedora, GNOME 50 sous Wayland ; KDE et X11 en bonus. Raccourci via le portail XDG GlobalShortcuts, pris en charge depuis GNOME 48 ([notes GNOME 48](https://release.gnome.org/48/developers/)). Fenêtre normale sans bordure, centrée : layer-shell n'est qu'expérimental sous GNOME. |
| Presse-papier | Lecture des types `image/png`, `image/jpeg` et `text/plain` (`wl-paste` sous Wayland). |
| Images | Redimensionnées à 1 568 px maximum sur le plus grand côté avant envoi ; fichiers temporaires dans `$XDG_RUNTIME_DIR`, supprimés à la fermeture. |
| Confidentialité | Rien n'est envoyé sans Entrée explicite. Historique local uniquement (`~/.local/share/declic`), purgeable en un clic. Clé API dans le trousseau du système (Secret Service), jamais en clair dans la config. |
| Robustesse | Message clair si : CLI `claude` absente ou non connectée, limite d'usage atteinte, pas d'image dans le presse-papier, réseau coupé. Annulation propre du sous-processus. |
| Accessibilité | 100 % utilisable au clavier ; thème clair/sombre suivant le système ; taille du texte réglable. |
| Maintenabilité | Fournisseurs (CLI, API) derrière une même interface ; config TOML documentée ; tests sur le parseur du flux JSON. |

## Architecture technique proposée

Un démon Rust lancé à l'ouverture de session garde la fenêtre GTK prête ; il enregistre lui-même le raccourci auprès du portail GlobalShortcuts, et le fournisseur isole la façon de joindre Claude. Une commande `declic toggle` reste disponible pour tester en ligne de commande.

&#91;embedded content: architecture · 3 zones, 9 composants\]

Le composant mis en avant, le fournisseur, est le seul à changer entre le mode A (CLI) et le mode B (clé API).

| Brique | Choix proposé | Pourquoi |
| --- | --- | --- |
| Langage | Rust | Binaire unique, démarrage rapide, même base que Teskad. |
| Interface | GTK4 + libadwaita (gtk4-rs 0.10, sans Relm4) | Apparence GNOME native : thème clair/sombre, couleur d'accent et typographie suivent le système. gtk4-rs reste en 0.10, la version imposée par gtk4cmark. |
| Rendu de réponse | MVP : `mdstream` découpe le flux en blocs, chaque bloc reçoit un `MarkdownView` de gtk4cmark, et les blocs de code sont rendus par Déclic (GtkSourceView 5, bouton Copier). Plus tard : crate `declic-markdown` (blocs de gtk4cmark pilotés par mdstream) ; LaTeX en TeX brut en v1 | Choix tranché par l'évaluation du 1er décembre (`eval/RESULTATS.md`) : coût d'environ 1 ms par fragment quelle que soit la longueur, syntaxe inachevée fermée provisoirement, et les blocs de code de gtk4cmark ne conviennent pas (hauteur, thème, pas de copie). |
| Presse-papier | commande `wl-paste` (wl-clipboard), lancée sans bloquer l'interface | `wl-clipboard-rs` exige un protocole que GNOME ne fournit pas, et le presse-papier de GTK exige que la fenêtre ait déjà le focus. |
| Raccourci | portail XDG GlobalShortcuts (crate `ashpd`, sans tokio), repli : raccourci personnalisé GNOME lançant `declic toggle` | Disponible sous GNOME 50, mais en version 1, qui ne transmet peut-être pas de jeton d'activation ; à vérifier. Hors Flatpak, le portail exige un fichier `.desktop` installé dont la ligne `Exec` est un chemin absolu. |
| Fournisseur A | sous-processus `claude -p` (`gio::Subprocess`), image en base64 sur l'entrée standard, flux lu ligne par ligne | Flux stream-json analysé en direct, dans la boucle de GTK, sans runtime asynchrone en plus. |
| Fournisseur B | client HTTP `ureq` dans un fil (sans tokio) vers l'API Messages, SSE ; clé rangée par `secret-tool` | Latence minimale ; repli côté serveur activé pour Sonnet 5.5 et Opus 5.5. |
| Config et données | TOML dans `~/.config/declic` (modifié par la fenêtre Réglages sans perdre les commentaires), historique SQLite dans `~/.local/share/declic` | Éditable à la main, interrogeable. Reprendre une conversation de l'historique relance Claude Code avec `--resume` : les sessions sont gardées sur disque tant que l'historique est activé, et effacées avec lui. |
| Secrets | Secret Service via `secret-tool` (libsecret) | Clé API hors du fichier de config. |

## Jalons

Quatre étapes, chacune utilisable au quotidien avant de passer à la suivante ; le jalon 0 sert à lever le principal risque (latence et images avec `claude -p`) avant d'écrire l'interface.

| Jalon | Contenu | Critère d'acceptation |
| --- | --- | --- |
| 0. Preuve de concept | Script en ligne de commande : lit l'image du presse-papier, appelle `claude -p` avec la consigne par défaut, affiche la réponse dans le terminal. | Une capture d'erreur Python et une capture de QCM reçoivent une réponse correcte ; latence mesurée et notée. |
| 1. MVP | Processus résident, raccourci global, menu flottant, streaming Markdown, Échap, copie (F1–F3, F6, F9–F14, F19). | Utilisé une semaine sans retour au navigateur pour ce type de question. |
| 2. Contexte et suivi | Actions rapides, ajout de contexte, questions de suivi, questions de Claude, config TOML (F7, F8, F15, F16, F20, F23). | Une erreur demandant 2 échanges se règle sans quitter le menu. |
| 3. Confort | Historique, « Ouvrir dans claude.ai », mode capture puis menu, icône de notification, mode clé API, langue (F4, F5, F17, F18, F21, F22). | Toutes les exigences « Devrait » livrées ; paquet RPM ou AppImage installable. |

## Questions ouvertes

**Décisions du 1er décembre**

| Question | Décision |
| --- | --- |
| Raccourci sous GNOME 50 | portail GlobalShortcuts |
| Clé API par défaut si `claude -p` dépasse 4 s | non, le mode A reste par défaut |
| Mode `--bare` de Claude Code | écarté : exige une clé API |
| Interface | GTK4 + libadwaita |
| Nom | Déclic |
| Mode révision | non ; à la place, un mode réponse très courte (F23) |
| Publication | usage personnel d'abord |
| Raccourci par défaut | Super+C |
| Rendu Markdown en GTK4 | MVP : mdstream + gtk4cmark, blocs de code rendus par Déclic ; crate declic-markdown plus tard |

## Sources

- [Abonnement Claude et facturation API séparée](https://support.claude.com/en/articles/9876003-i-subscribe-to-claude-pro-why-do-i-have-to-pay-separately-for-api-usage-on-console)
- [Agent SDK et `claude -p` avec un forfait Claude](https://support.claude.com/en/articles/15036540-use-the-claude-agent-sdk-with-your-claude-plan)
- [Claude Code — conditions et authentification](https://code.claude.com/docs/en/legal-and-compliance)
- [Claude Code — mode headless (`-p`, stream-json, `--resume`)](https://code.claude.com/docs/en/headless)
- [Modèles et tarifs de l'API](https://platform.claude.com/docs/en/models/overview)
