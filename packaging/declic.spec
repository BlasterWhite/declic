# RPM de Déclic (Fedora). Construit par scripts/rpm.sh.
Name:           declic
Version:        0.3.0
Release:        1%{?dist}
Summary:        Capture d'écran → Claude, en deux gestes
License:        LicenseRef-Proprietary-Personal
Source0:        %{name}-%{version}.tar.gz

BuildRequires:  cargo
BuildRequires:  rust
BuildRequires:  gtk4-devel
BuildRequires:  libadwaita-devel
BuildRequires:  gtksourceview5-devel
BuildRequires:  sqlite-devel
BuildRequires:  desktop-file-utils

Requires:       gtk4
Requires:       libadwaita
Requires:       gtksourceview5
Requires:       wl-clipboard
Requires:       libsecret
Requires:       xdg-desktop-portal-gnome
Recommends:     gnome-shell-extension-appindicator

%description
Lanceur rapide pour GNOME : capture une zone de l'écran, appuie sur Super+C,
et Claude répond sur ce que montre la capture. Passe par la CLI officielle
Claude Code (abonnement) ou par une clé API.

# Binaire Rust : pas de paquet debuginfo séparé.
%global debug_package %{nil}

%prep
%autosetup

%build
# %{declic_target} permet de réutiliser un dossier target existant (scripts/rpm.sh).
export CARGO_TARGET_DIR=%{?declic_target}%{!?declic_target:%{_builddir}/%{name}-%{version}/target}
cargo build --release -p declic -j 2

%install
export CARGO_TARGET_DIR=%{?declic_target}%{!?declic_target:%{_builddir}/%{name}-%{version}/target}
install -Dm755 $CARGO_TARGET_DIR/release/declic %{buildroot}%{_bindir}/declic
install -Dm644 data/fr.declic.Declic.desktop %{buildroot}%{_datadir}/applications/fr.declic.Declic.desktop
# Démarrage automatique : fourni, mais à activer par chaque utilisateur (voir README).
install -Dm644 data/fr.declic.Declic-autostart.desktop %{buildroot}%{_datadir}/declic/fr.declic.Declic-autostart.desktop
install -Dm644 declic/data/icons/fr.declic.Declic.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/fr.declic.Declic.svg
install -Dm644 declic/data/icons/fr.declic.Declic-symbolic.svg %{buildroot}%{_datadir}/icons/hicolor/symbolic/apps/fr.declic.Declic-symbolic.svg

%check
desktop-file-validate %{buildroot}%{_datadir}/applications/fr.declic.Declic.desktop

%files
%doc README.md
%{_bindir}/declic
%{_datadir}/applications/fr.declic.Declic.desktop
%{_datadir}/declic/
%{_datadir}/icons/hicolor/scalable/apps/fr.declic.Declic.svg
%{_datadir}/icons/hicolor/symbolic/apps/fr.declic.Declic-symbolic.svg

%changelog
* Tue Dec 01 2026 Déclic - 0.3.0-1
- Jalon 3 : historique, réglages, mode clé API, capture puis menu, icône de notification.
