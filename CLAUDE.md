# urblightning: Hinweise für die Arbeit an diesem Repo

Fork bzw. lokaler Klon von `niklas-urbantke/urblightning`, weiterentwickelt für
den Rechner mit MSI MPG B650 EDGE WIFI, Sharkoon SKILLER SGM50W (Maus) und
Sharkoon SKILLER SGK50 S3 (Tastatur), Fedora/Nobara, NVIDIA RTX 4070.

- **Stand und Wissen:** `PROJECT_STATE.md` ist die Wahrheit über das Projekt,
  Protokolle stehen in `docs/protokolle/`.
- **Was als Nächstes kommt:** `ROADMAP.md`, sortiert von einfach nach
  aufwendig. Erledigtes von dort nach `PROJECT_STATE.md` übertragen.

## Regeln

- Commits nur nach Rückfrage, **ohne Hinweis auf ein Werkzeug** (keine
  Co-Authored-By-Zeile). Gearbeitet wird auf eigenen Branches, nicht auf
  `main`. Pushen nach `origin` nur auf ausdrückliche Anweisung, das Repo
  gehört Niklas. Die Sharkoon-Arbeit liegt auf `sharkoon-sgm50w`.
- Projektregeln aus `PROJECT_STATE.md` gelten: Bezeichner Englisch, Kommentare
  Deutsch, keine Stilangaben im Markup, Doku parallel in HTML.
- In Texten, die die Oberfläche zeigt, echte Umlaute. Bezeichner bleiben ASCII.
- An Geräte nie geratene Kommandos schicken. Erst lesen, Schreiben nur mit
  gesicherter Quelle, gefährliche Kommandos namentlich sperren.

## Bauen, installieren, testen

```bash
npm --prefix ui run build
touch src-tauri/src/lib.rs src-tauri/build.rs   # sonst bettet Tauri die neue Oberflaeche nicht ein
cargo build --release -p urblightning
packaging/desktop/install.sh                    # nach jedem Bau, Menueeintrag startet die Kopie
cargo test --workspace
python3 tools/pruefen-oberflaeche.py
```

- Beenden mit `pkill -x urblightning`, nie `pkill -f` (trifft die eigene Shell).
- Während der Sharkoon-Werkzeuge (`cargo run -p urb-drivers --example
  sharkoon-…`) die App beenden, sonst laufen die Abfragen durcheinander.
- Die SGM50W schläft im Funkbetrieb nach wenigen Sekunden. Für Tests am Gerät
  die Maus bewegen lassen.
