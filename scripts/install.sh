#!/usr/bin/env bash
# Installe Déclic pour l'utilisateur courant.
#   scripts/install.sh              binaire + fichier .desktop (requis par le portail GlobalShortcuts)
#   scripts/install.sh --autostart  + démarrage du processus résident à l'ouverture de session
#   scripts/install.sh --uninstall  retire tout
set -euo pipefail
cd "$(dirname "$0")/.."
BIN="$HOME/.local/bin/declic"
APPS="$HOME/.local/share/applications/fr.declic.Declic.desktop"
AUTO="$HOME/.config/autostart/fr.declic.Declic.desktop"

if [[ "${1:-}" == "--uninstall" ]]; then
  "$BIN" quit 2>/dev/null || true
  rm -f "$BIN" "$APPS" "$AUTO" "$HOME/.local/share/icons/hicolor/scalable/apps/fr.declic.Declic.svg" \
    "$HOME/.local/share/icons/hicolor/symbolic/apps/fr.declic.Declic-symbolic.svg"
  echo "Déclic désinstallé (la config ~/.config/declic est conservée)."
  exit 0
fi

cargo build --release -p declic
"$BIN" quit 2>/dev/null || true
install -Dm755 target/release/declic "$BIN"
# Chemin absolu : le portail ne connaît pas forcément ~/.local/bin dans son PATH.
install -Dm644 /dev/null "$APPS"
sed "s|^Exec=declic|Exec=$BIN|" data/fr.declic.Declic.desktop > "$APPS"
# Icône de l'application et version symbolique (design-system/logos)
ICONS="$HOME/.local/share/icons/hicolor"
install -Dm644 declic/data/icons/fr.declic.Declic.svg "$ICONS/scalable/apps/fr.declic.Declic.svg"
install -Dm644 declic/data/icons/fr.declic.Declic-symbolic.svg "$ICONS/symbolic/apps/fr.declic.Declic-symbolic.svg"
gtk-update-icon-cache -q -t "$ICONS" 2>/dev/null || true
update-desktop-database -q "$HOME/.local/share/applications" 2>/dev/null || true
if [[ "${1:-}" == "--autostart" ]]; then
  install -Dm644 /dev/null "$AUTO"
  sed "s|^Exec=declic|Exec=$BIN|" data/fr.declic.Declic-autostart.desktop > "$AUTO"
  echo "Démarrage automatique activé : $AUTO"
fi
echo "Installé : $BIN"
echo "Lancer : declic daemon   (puis Super+C, ou : declic toggle)"
