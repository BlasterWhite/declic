<p align="center">
  <img src="design-system/logos/declic-wordmark.svg" alt="Déclic" height="72">
</p>

<p align="center">
  <a href="https://github.com/BlasterWhite/declic/actions/workflows/build.yml"><img src="https://github.com/BlasterWhite/declic/actions/workflows/build.yml/badge.svg" alt="Build"></a>
</p>

<p align="center"><b>Capture d'écran → Claude, en deux gestes.</b><br>
Un lanceur clavier pour GNOME : tu captures une zone, tu appuies sur <kbd>Super</kbd>+<kbd>C</kbd>, Claude répond.</p>

<p align="center">
  <img src="maquettes/png/01-menu-ouvert.png" alt="Menu ouvert avec la capture jointe et les actions rapides" width="49%">
  <img src="maquettes/png/02-reponse-en-direct.png" alt="Réponse affichée en direct" width="49%">
</p>

Demander à Claude « c'est quoi cette erreur ? » prend d'habitude cinq ou six gestes : capturer, ouvrir le navigateur, trouver claude.ai, coller, écrire la consigne, attendre. Déclic les réduit à deux. Il marche sur n'importe quelle fenêtre : terminal, IDE, PDF, page web, quiz.

## Fonctionnalités

- **Capture d'abord.** L'image du presse-papier est jointe à l'ouverture du menu (quel que soit l'outil de capture). <kbd>Super</kbd>+<kbd>Maj</kbd>+<kbd>C</kbd> lance l'outil de capture de GNOME puis ouvre le menu.
- **Consigne qui s'adapte.** Une question reçoit la réponse d'abord, une erreur reçoit la cause, le correctif et la vérification, un document reçoit un résumé.
- **Actions rapides** filtrables au clavier : Répondre, Réponse courte, Corriger l'erreur, Expliquer simplement, Extraire le texte, Traduire, Résumer… Elles se modifient dans un fichier de réglages, sans recompiler.
- **Réponse en direct** en Markdown : code coloré avec bouton Copier (<kbd>Alt</kbd>+<kbd>1</kbd>, <kbd>Alt</kbd>+<kbd>2</kbd>…), tableaux, première ligne en synthèse. Premier mot en environ 0,7 s.
- **Conversation.** Questions de suivi dans la même fenêtre, et Claude peut demander une précision.
- **Historique local** des 50 dernières conversations (<kbd>Ctrl</kbd>+<kbd>H</kbd>), reprises là où elles s'étaient arrêtées.
- **Deux accès à Claude** : la CLI officielle Claude Code avec ton abonnement (par défaut), ou une clé API.
- **Tout au clavier**, thème clair et sombre suivant GNOME, icône dans la zone de notification.

## Prérequis

- Fedora avec GNOME sous Wayland (testé sur GNOME 50).
- [Claude Code](https://code.claude.com) installé et connecté (`claude login`), ou une clé API Anthropic.
- `wl-clipboard`, et `libsecret` pour le mode clé API.
- Pour compiler : Rust, `gtk4-devel`, `libadwaita-devel`, `gtksourceview5-devel`, `sqlite-devel`.
- Pour l'icône de notification : l'extension GNOME *AppIndicator and KStatusNotifierItem Support*.

```bash
sudo dnf install gtk4-devel libadwaita-devel gtksourceview5-devel sqlite-devel wl-clipboard libsecret
```

## Installation

**Depuis une release** (Fedora 44, x86_64) : télécharge le RPM sur la [page des releases](https://github.com/BlasterWhite/declic/releases), puis :

```bash
sudo dnf install ./declic-*.rpm
```

**Depuis les sources, pour l'utilisateur courant** (binaire dans `~/.local/bin`) :

```bash
scripts/install.sh               # compile et installe
scripts/install.sh --autostart   # et démarre Déclic à l'ouverture de session
scripts/install.sh --uninstall   # retire tout (la config est gardée)
```

**En paquet RPM** :

```bash
scripts/rpm.sh                   # → target/rpm/RPMS/x86_64/declic-*.rpm
sudo dnf install target/rpm/RPMS/x86_64/declic-*.rpm
cp /usr/share/declic/fr.declic.Declic-autostart.desktop ~/.config/autostart/   # démarrage automatique
```

Au premier lancement (`declic daemon`), GNOME demande d'autoriser les raccourcis <kbd>Super</kbd>+<kbd>C</kbd> et <kbd>Super</kbd>+<kbd>Maj</kbd>+<kbd>C</kbd>. Si le portail n'est pas disponible, crée des raccourcis personnalisés dans *Paramètres > Clavier* qui lancent `declic toggle` et `declic capture`.

> La compilation de Rust demande beaucoup de mémoire. Le projet limite cargo à 2 tâches en parallèle (`.cargo/config.toml`). Sur une machine à moins de 8 Go, compile dans une enveloppe limitée :
> `systemd-run --user --scope -p MemoryMax=4G cargo build -p declic`

## Utilisation

| Touche | Action |
| --- | --- |
| <kbd>Super</kbd>+<kbd>C</kbd> | Ouvrir ou fermer le menu |
| <kbd>Super</kbd>+<kbd>Maj</kbd>+<kbd>C</kbd> | Capturer une zone, puis ouvrir le menu |
| <kbd>Entrée</kbd> | Exécuter l'action sélectionnée, envoyer la question, réessayer après une erreur |
| <kbd>Ctrl</kbd>+<kbd>Entrée</kbd> | Réponse courte (la lettre du QCM, une valeur, une commande) |
| Taper du texte | Filtrer les actions ; sinon, le texte part comme question |
| <kbd>Tab</kbd> | Garder le texte tapé comme précision |
| <kbd>Maj</kbd>+<kbd>Entrée</kbd> | Nouvelle ligne |
| <kbd>Ctrl</kbd>+<kbd>V</kbd>, glisser-déposer | Joindre une autre image |
| <kbd>Retour arrière</kbd> (champ vide) | Retirer le dernier élément joint |
| <kbd>Échap</kbd> | Arrêter la réponse en cours, sinon fermer |
| <kbd>Ctrl</kbd>+<kbd>C</kbd> | Copier toute la réponse |
| <kbd>Alt</kbd>+<kbd>1</kbd>…<kbd>9</kbd> | Copier un bloc de code |
| <kbd>Ctrl</kbd>+<kbd>H</kbd> | Historique (<kbd>Entrée</kbd> rouvre, <kbd>Suppr</kbd> supprime) |
| <kbd>Ctrl</kbd>+<kbd>N</kbd> | Nouvelle conversation |
| <kbd>Ctrl</kbd>+<kbd>M</kbd> | Changer de modèle avant la première question |
| <kbd>Ctrl</kbd>+<kbd>O</kbd> | Continuer dans claude.ai (copie la capture et ouvre le site) |
| <kbd>Ctrl</kbd>+<kbd>,</kbd> | Réglages |

En ligne de commande : `declic toggle | show | capture | history | settings | quit`.

## Réglages

La fenêtre **Réglages** (<kbd>Ctrl</kbd>+<kbd>,</kbd>) couvre le mode d'accès, le modèle, la clé API, la langue des réponses, la réponse courte par défaut et l'historique. Tout est aussi dans `~/.config/declic/config.toml`, commenté, y compris la consigne système et les actions rapides :

```toml
[[actions]]
name = "Corriger l'erreur"
description = "Donne uniquement le correctif, prêt à copier"
icon = "declic-corriger-symbolic"
prompt = "Donne uniquement le correctif, prêt à copier."
shortcut = "<Alt>e"   # facultatif
model = "opus"        # facultatif
```

## Accès à Claude

| | Claude Code (par défaut) | Clé API |
| --- | --- | --- |
| Coût | inclus dans l'abonnement Claude | paiement à l'usage |
| Fonctionnement | lance la CLI officielle `claude -p` | appelle l'API Messages |
| Clé | aucune (connexion `claude login`) | rangée dans le trousseau GNOME, jamais dans un fichier |

En mode Claude Code, Déclic lance uniquement le binaire officiel `claude`, depuis un dossier vide et sans outils. Il ne lit, ne copie et ne réutilise jamais le jeton de connexion. Les [conditions de Claude Code](https://code.claude.com/docs/en/legal-and-compliance) réservent cet usage à toi : Déclic est un outil personnel, pas un service à partager. Les requêtes comptent dans les limites d'usage de ton abonnement.

En mode clé API, Sonnet 5.5 et Opus 5.5 ont le repli côté serveur activé : une demande déclinée par les filtres de sécurité est reprise par un autre modèle au lieu de s'arrêter.

## Confidentialité

- Rien n'est envoyé à Claude avant <kbd>Entrée</kbd>. Ouvrir le menu prépare Claude Code sans rien lui transmettre.
- L'historique reste sur l'ordinateur (`~/.local/share/declic/historique.sqlite3`). Il se désactive ou s'efface en un clic dans les Réglages, ce qui supprime aussi les sessions de Claude Code correspondantes.
- En mode clé API, les captures ne sont pas gardées dans l'historique (seulement une miniature).

## Développement

```bash
cargo build -p declic
cargo test -p declic                       # tests unitaires
declic daemon &                            # puis, pour piloter le menu sans clavier :
declic show; declic _type "texte"; declic _send; declic _snapshot /tmp/menu.png
ADW_DEBUG_COLOR_SCHEME=prefer-light declic daemon   # forcer le thème clair
```

| Dossier | Contenu |
| --- | --- |
| `declic/` | l'application (Rust, GTK4 + libadwaita) |
| `Cahier des charges.md` | le cahier des charges (exigences F1 à F23) |
| `design-system/`, `maquettes/` | charte graphique, jetons, logos et maquettes de chaque état du menu |
| `poc/` | preuve de concept en Python (jalon 0) et mesures de latence |
| `eval/` | évaluation des moteurs de rendu Markdown en streaming ([résultats](eval/RESULTATS.md)) |
| `packaging/`, `scripts/` | paquet RPM, installation |

Choix techniques principaux :
- un seul processus résident (application GTK unique sur D-Bus), raccourcis par le portail XDG GlobalShortcuts ;
- un processus `claude -p --input-format stream-json` par conversation, qui reçoit l'image en base64 sur son entrée standard (3 s plus rapide que la lecture d'un fichier) ;
- rendu Markdown par blocs avec `mdstream` et `gtk4cmark`, à coût constant quelle que soit la longueur de la réponse.

`CLAUDE.md` détaille l'architecture pour les contributions faites avec Claude Code.

## État

Jalons 0 à 3 du cahier des charges livrés. Limites connues :
- le code dans une liste à puces garde le rendu de `gtk4cmark` ; le LaTeX s'affiche en texte brut ;
- « Continuer dans claude.ai » copie la capture, pas la question en même temps ;
- le portail GlobalShortcuts de GNOME 50 (version 1) ne transmet peut-être pas de jeton d'activation : si le menu ne prend pas le focus, utilise un raccourci personnalisé GNOME.

## Licence

Aucune licence n'est encore choisie : le code est publié pour consultation, usage personnel d'abord.
