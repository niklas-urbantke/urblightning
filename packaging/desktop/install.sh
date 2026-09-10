#!/usr/bin/env bash
#
# Installiert urblightning fuer den angemeldeten Nutzer: Programm, Symbole,
# Menueeintrag und auf Wunsch eine Verknuepfung auf der Arbeitsflaeche.
#
# Braucht keine Systemverwalterrechte, es wird ausschliesslich unterhalb von
# ~/.local geschrieben. Die Geraeteberechtigungen sind davon unabhaengig und
# werden mit packaging/udev/install.sh gesetzt.
#
#   packaging/desktop/install.sh              nur Menueeintrag
#   packaging/desktop/install.sh --desktop    zusaetzlich auf die Arbeitsflaeche

set -euo pipefail

PROJECT_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
BINARY="${PROJECT_ROOT}/target/release/urblightning"

BIN_DIR="${HOME}/.local/bin"
APP_DIR="${HOME}/.local/share/applications"
ICON_ROOT="${HOME}/.local/share/icons/hicolor"

DESKTOP_FILE="urblightning.desktop"

if [[ ! -x "$BINARY" ]]; then
    echo "Das Programm fehlt: ${BINARY}" >&2
    echo "Vorher bauen mit:" >&2
    echo "    npm --prefix ui run build" >&2
    echo "    cargo build --release -p urblightning" >&2
    exit 1
fi

# Programm

install -d "$BIN_DIR"
install -m 0755 "$BINARY" "${BIN_DIR}/urblightning"
echo "Programm nach ${BIN_DIR}/urblightning kopiert"

# Symbole in den ueblichen Groessen

for size in 32 128 256 512; do
    source_icon="${PROJECT_ROOT}/src-tauri/icons/${size}x${size}.png"
    [[ -f "$source_icon" ]] || continue

    target_dir="${ICON_ROOT}/${size}x${size}/apps"
    install -d "$target_dir"
    install -m 0644 "$source_icon" "${target_dir}/urblightning.png"
done

# Die Vektorfassung skaliert verlustfrei und wird von Plasma bevorzugt
if [[ -f "${PROJECT_ROOT}/src-tauri/icons/icon.svg" ]]; then
    install -d "${ICON_ROOT}/scalable/apps"
    install -m 0644 "${PROJECT_ROOT}/src-tauri/icons/icon.svg" "${ICON_ROOT}/scalable/apps/urblightning.svg"
fi
echo "Symbole nach ${ICON_ROOT} kopiert"

# Menueeintrag
#
# Der Platzhalter fuer das Programm wird durch den tatsaechlichen Pfad ersetzt.
# Ein blosser Programmname genuegt nicht: die Arbeitsumgebung startet Eintraege
# mit dem Suchpfad der Anmeldesitzung, und darin fehlt ~/.local/bin haeufig.

SOURCE_DESKTOP="$(dirname "${BASH_SOURCE[0]}")/${DESKTOP_FILE}"
PREPARED_DESKTOP="$(mktemp)"
trap 'rm -f "$PREPARED_DESKTOP"' EXIT

sed "s|@BINARY@|${BIN_DIR}/urblightning|" "$SOURCE_DESKTOP" > "$PREPARED_DESKTOP"

install -d "$APP_DIR"
install -m 0644 "$PREPARED_DESKTOP" "${APP_DIR}/${DESKTOP_FILE}"
echo "Menueeintrag nach ${APP_DIR}/${DESKTOP_FILE} kopiert"

# Zwischenspeicher auffrischen, sonst taucht der Eintrag erst nach dem
# naechsten Anmelden auf. Fehlt das Werkzeug, ist das kein Grund abzubrechen.
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q "$APP_DIR" || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t -f "$ICON_ROOT" || true

# Verknuepfung auf der Arbeitsflaeche

if [[ "${1:-}" == "--desktop" ]]; then
    # Der Ordner heisst je nach Spracheinstellung anders
    desktop_dir="$(xdg-user-dir DESKTOP 2>/dev/null || echo "${HOME}/Desktop")"

    if [[ -d "$desktop_dir" ]]; then
        # Auf der Arbeitsflaeche muss die Datei ausfuehrbar sein, sonst zeigt
        # Plasma statt des Symbols einen Hinweis auf eine nicht vertraute Datei.
        # Der Schluessel zum Vertrauen steht bereits in der Vorlage, damit die
        # Datei nicht nachtraeglich umgeschrieben und dabei umsortiert wird.
        install -m 0755 "$PREPARED_DESKTOP" "${desktop_dir}/${DESKTOP_FILE}"
        echo "Verknuepfung nach ${desktop_dir}/${DESKTOP_FILE} gelegt"
    else
        echo "Kein Ordner fuer die Arbeitsflaeche gefunden, uebersprungen" >&2
    fi
fi

echo
echo "Fertig. Aufruf ueber das Anwendungsmenue oder im Terminal mit: urblightning"
