#!/usr/bin/env bash
#
# Erzeugt aus jeder HTML-Datei der Dokumentation eine PDF-Fassung.
#
# Gedruckt wird mit einem Browser, weil das Stylesheet eigene Druckregeln
# mitbringt und nur eine echte Browser-Engine sie richtig umsetzt. Werkzeuge
# wie wkhtmltopdf beherrschen die verwendeten Regeln nicht vollstaendig.
#
# Gedruckt wird ueber einen kurzlebigen Webserver auf dem eigenen Rechner und
# nicht ueber file://. Grund: der Browser legt jeden Verweis als absolute
# Adresse in das PDF. Bei file:// steht dann das Heimatverzeichnis dessen
# darin, der gedruckt hat, und das steht anschliessend im Repository. Ueber
# den Webserver sind es harmlose localhost-Adressen.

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

if ! command -v python3 >/dev/null 2>&1; then
    echo "python3 wird fuer den Webserver gebraucht." >&2
    exit 1
fi

# Freien Port suchen und den Server nur auf die eigene Maschine binden
PORT="$(python3 -c '
import socket
s = socket.socket()
s.bind(("127.0.0.1", 0))
print(s.getsockname()[1])
s.close()
')"

python3 -m http.server "$PORT" --bind 127.0.0.1 --directory "$DOCS_DIR" >/dev/null 2>&1 &
SERVER_PID=$!
trap 'kill "$SERVER_PID" 2>/dev/null || true' EXIT

# Warten, bis der Server annimmt. Ohne das druckt der Browser eine Fehlerseite.
for _ in $(seq 50); do
    if python3 -c "
import socket, sys
try:
    socket.create_connection(('127.0.0.1', $PORT), 0.2).close()
except OSError:
    sys.exit(1)
" 2>/dev/null; then
        break
    fi
    sleep 0.1
done

echo "Drucke mit ${BROWSER} ueber 127.0.0.1:${PORT}"

count=0
while IFS= read -r -d '' html; do
    pdf="${html%.html}.pdf"
    relative="${html#"${DOCS_DIR}/"}"

    # --no-pdf-header-footer laesst Pfad und Datum weg, die sonst auf jeder
    # Seite stehen und den Rand verschmutzen
    "$BROWSER" \
        --headless \
        --disable-gpu \
        --no-sandbox \
        --no-pdf-header-footer \
        --print-to-pdf="$pdf" \
        "http://127.0.0.1:${PORT}/${relative}" 2>/dev/null

    echo "  $(basename "$pdf")"
    count=$((count + 1))
done < <(find "$DOCS_DIR" -name '*.html' -print0)

echo "${count} PDF-Dateien erzeugt."
