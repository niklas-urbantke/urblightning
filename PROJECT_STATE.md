# Projektstand urblightning

Diese Datei ist die Wahrheit ueber den Stand des Projekts. Sie wird bei jeder
Aenderung mitgefuehrt. Wer neu dazukommt, braucht ausser diesem Repo nichts.

Stand: 10.09.2026

## Was das Projekt ist

Eine Verwaltung der RGB-Beleuchtung unter Linux fuer einen konkreten Rechner:
MSI MPG B550 Gaming Plus, Tastatur Trust GXT 871 ZORA, Maus Trust GXT 923 YBAR.
Geschrieben in Rust mit Tauri, Oberflaeche als Webtechnik ohne Rahmenwerk.

## Zielrechner

| Bauteil | Bezeichnung | USB-Kennung | Stand |
| --- | --- | --- | --- |
| Mainboard | MSI MPG B550 Gaming Plus (MS-7C56) | 1462:7C56 | angesteuert |
| Tastatur | Trust GXT 871 ZORA | 145F:0348 | angesteuert |
| Maus | Trust GXT 923 YBAR | 145F:030F | erkannt, Protokoll fehlt |
| Grafikkarte | AMD Radeon RX 9060 XT (Navi 44) | PCI 2d:00.0 | keine Beleuchtung |

Betriebssystem Arch Linux, Kernel 7.2, KDE auf X11.

## Aufbau

Ein Cargo-Workspace mit vier Bibliotheken und der Anwendung. Die Reihenfolge
entspricht der Abhaengigkeit von unten nach oben.

| Kiste | Aufgabe | Kennt Hardware |
| --- | --- | --- |
| `crates/urb-core` | Farben, Geraete, Zonen, Effekte, Profile | nein |
| `crates/urb-config` | Profile und Einstellungen auf der Platte | nein |
| `crates/urb-drivers` | Treiber je Hersteller, HID-Transport | ja |
| `crates/urb-engine` | Effekte rechnen, Profile umsetzen, Hintergrundfaden | ja |
| `src-tauri` | Fenster, Aufrufe der Oberflaeche, Symbol in der Leiste | nein |
| `ui` | Oberflaeche, Vite ohne Rahmenwerk | nein |

Jeder Treiber trennt Protokoll und Transport. Das Protokoll fasst nur Bytes an
und ist ohne die betreffende Hardware testbar. Das ist bei Geraeten ohne
oeffentliche Spezifikation die einzige Absicherung gegen stille Regressionen.

### Zwei Wege, einen Effekt darzustellen

- **Firmware**: Der Effekt wird an das Geraet uebergeben und laeuft dort. Er
  bleibt bestehen, wenn urblightning beendet wird.
- **Direktmodus**: urblightning rechnet jedes Bild und schickt Farbwerte. Jeder
  Effekt ist moeglich, aber nur solange die Anwendung laeuft.

Die Entscheidung faellt in `crates/urb-engine/src/planner.rs`, und zwar je
Geraet, nicht je Zone: der Direktmodus ist bei jeder bekannten Hardware eine
Eigenschaft des gesamten Geraets.

## Gesicherte Protokollkenntnis

Die vollstaendigen Angaben stehen unter `docs/protokolle/`. Kurzfassung:

### MSI Mystic Light, 185-Byte-Generation

- Feature-Report `0x52`, 185 Byte, les- und schreibbar
- Feature-Report `0x53`, 725 Byte, Direktmodus, nur schreibbar
- Zonen auf diesem Board: Onboard bei Byte 74 mit sechs Nebenblocks,
  JRGB1 bei 1, JRAINBOW1 bei 31, JRAINBOW2 bei 42
- Byte 184 weist die Firmware an, in ihren Flash-Speicher zu schreiben.
  **Es bleibt im Alltagsbetrieb immer null.** Fuer dieses Board sind Faelle
  belegt, in denen das Sichern die Beleuchtung dauerhaft lahmgelegt hat.
- Beim Schreiben wird zweimal gesendet: erst der gelesene Zustand, dann der
  neue. Ohne die erste Sendung verschluckt die Firmware Aenderungen.

### Trust GXT 871 ZORA

Quelle: die Herstellersoftware ist eine Electron-Anwendung, deren JavaScript
die Pakete unverschluesselt zusammenbaut. Der Auftragshersteller ist G-SPY, die
Firmware-Reihe heisst dort Strike.

- Alles laeuft ueber Feature-Report `0x07`, 520 Byte einschliesslich Kennung
- Aufbau: `[0]` Kennung, `[1]` Kommando, `[2]` Argument, Nutzdaten ab `[8]`
- Kommando `0x82` liest den Konfigurationsblock, `0x02` schreibt ihn zurueck
- Im Block: `[9]` Effekt, `[10]` Helligkeit 0 bis 4, `[11]` Tempo 1 bis 4,
  `[12 + Effektnummer]` Platz in der Farbliste, `[28]` Windows-Sperre,
  `[29]` Laufrichtung
- Kommando `0x07` schreibt ein Bild: 126 Leuchtstellen in drei getrennten
  Farbebenen, Rot ab `[8]`, Gruen ab `[134]`, Blau ab `[260]`
- Kommando `0xA6` legt die Einstellungen dauerhaft ab
- Die Firmware kennt nur sieben feste Farben, keine freien Farbwerte. Freie
  Farben gibt es nur im Direktmodus.

**Gesperrt und niemals zu senden:** `0x30` wechselt in das Ladeprogramm, `0x32`
schreibt Firmware-Bloecke, `0x01` mit Argument `0xFF` setzt ueber das
Ladeprogramm zurueck. Die Sperre steht in
`crates/urb-drivers/src/trust/keyboard/protocol.rs` und wird zur Laufzeit
geprueft.

### Trust GXT 923 YBAR

Kein Protokoll bekannt. Das Steuerinterface ist Nummer 2, herstellereigene
Sammlung auf Usage Page `0xFF01`, 64 Byte ein und aus, ohne Report-Kennung.
Kein offenes Projekt unterstuetzt dieses Modell.

Der naechste Schritt waere ein Mitschnitt der Herstellersoftware. Anleitung in
`docs/protokolle/trust-ybar.html`.

## Was noch offen ist

1. **Ueberpruefung an der echten Hardware.** Beide Treiber sind geschrieben und
   durch Tests des Protokolls abgesichert, aber noch nie mit angeschlossenem
   Geraet ausgefuehrt worden, weil die Geraeteberechtigungen fehlten. Das ist
   der naechste Schritt.
2. **Maus GXT 923.** Braucht einen USB-Mitschnitt.
3. **Bildschirmfotos** fuer die Liesmich-Datei. Setzen eine laufende Anwendung
   mit erkannten Geraeten voraus.
4. **Bruecke zu OpenRGB** als Rueckfallweg fuer Geraete ohne eigenen Treiber,
   etwa Speicherriegel ueber den SMBus. Vorgesehen in den Einstellungen unter
   `openrgb_bridge`, noch nicht umgesetzt.
5. **Auslieferung.** AppImage und Debian-Paket sind in `tauri.conf.json`
   vorbereitet, aber noch nie gebaut worden. Es gibt bisher keine Ablaeufe fuer
   automatische Erstellung.

## Einrichtung auf einem frischen System

```bash
sudo packaging/udev/install.sh     # einmalig, sonst kein Geraetezugriff
npm --prefix ui install
cargo run -p urb-drivers --example probe    # zeigt, was gefunden wird
npm --prefix ui run build && cargo run -p urblightning
```

## Regeln fuer dieses Projekt

- Rein oertliche Versionsverwaltung, bis ein Push ausdruecklich angewiesen wird
- Nach jeder Aenderung ein Commit, ohne Hinweis auf ein Werkzeug
- Niemals Stilangaben im Markup, Stile immer in eigenen Dateien
- Zusammengehoerige Funktionsbausteine in eigene Dateien
- Bezeichner auf Englisch, Kommentare auf Deutsch
- Umlaute nur dort, wo sie hingehoeren, nie im Quelltext von Bezeichnern
- Keine Gedankenstriche in laenglicher Form, keine Bildzeichen in Liesmich-Dateien
- Doku parallel in HTML, daraus PDF, beim ersten Push angelegt und danach gepflegt
- Vor jedem Push die Liesmich-Datei aktualisieren
- Nach jedem Release Artefakte und Speicher der Ablaeufe leeren

## Verlauf

| Commit | Inhalt |
| --- | --- |
| Kern und Konfiguration | Domaenenmodell, Farben, Profile, Ablage |
| MSI-Treiber und udev | Mystic Light, HID-Transport, Berechtigungen |
| Effektmaschine | Zeitbasis, Effekte, Planer, Hintergrundfaden |
| Trust erkannt | Beide Geraete sichtbar, bewusst nicht angesteuert |
| Anwendungsschale | Tauri, Aufrufe, Oberflaeche, Symbol in der Leiste |
| Tastatur angesteuert | Protokoll aus der Herstellersoftware gewonnen |
