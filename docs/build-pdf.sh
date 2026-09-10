#!/usr/bin/env bash
#
# Erzeugt aus jeder HTML-Datei der Dokumentation eine PDF-Fassung.
#
# Gedruckt wird mit einem Browser, weil das Stylesheet eigene Druckregeln
# mitbringt und nur eine echte Browser-Engine sie richtig umsetzt. Werkzeuge
# wie wkhtmltopdf beherrschen die verwendeten Regeln nicht vollstaendig.

set -euo pipefail

DOCS_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# Der erste gefundene Browser gewinnt. Chromium und Chrome teilen sich die
# Befehlszeile, deshalb reicht eine gemeinsame Behandlung.
find_browser() {
    for candidate in chromium chromium-browser google-chrome google-chrome-stable brave; do
        if command -v "$candidate" >/dev/null 2>&1; then
            echo "$candidate"
            return 0
        fi
    done
    return 1
}

if ! BROWSER="$(find_browser)"; then
    echo "Kein Browser zum Drucken gefunden." >&2
    echo "Benoetigt wird chromium, google-chrome oder brave." >&2
    echo "Unter Arch: sudo pacman -S chromium" >&2
    exit 1
fi

echo "Drucke mit ${BROWSER}"

count=0
while IFS= read -r -d '' html; do
    pdf="${html%.html}.pdf"

    # --no-pdf-header-footer laesst Pfad und Datum weg, die sonst auf jeder
    # Seite stehen und den Rand verschmutzen
    "$BROWSER" \
        --headless \
        --disable-gpu \
        --no-sandbox \
        --no-pdf-header-footer \
        --print-to-pdf="$pdf" \
        "file://${html}" 2>/dev/null

    echo "  $(basename "$pdf")"
    count=$((count + 1))
done < <(find "$DOCS_DIR" -name '*.html' -print0)

echo "${count} PDF-Dateien erzeugt."
