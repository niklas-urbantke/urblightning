# Roadmap urblightning

Wünsche für die Weiterentwicklung auf dem Rechner mit MSI MPG B650 EDGE WIFI,
Sharkoon SKILLER SGM50W und SGK50 S3. Sortiert vom einfachsten zum
aufwendigsten Vorhaben. Was erledigt ist, wandert nach `PROJECT_STATE.md`.

Stand: 13.10.2026

## Erledigt

- **Logo Glühbirne statt Blitz.** App-Symbol in allen Größen und Symbol in der
  Kopfzeile, am 13.10.2026.
- **Auf dem Rechner installiert** unter `~/.local`, mit Menüeintrag. Unter
  NVIDIA setzt die App `WEBKIT_DISABLE_DMABUF_RENDERER` beim Start selbst.

## 1. Tastatur Sharkoon SKILLER SGK50 S3 (`3555:3663`)

**Aufwand: klein.** Wird heute über VIA gesteuert.

- Die Tastatur hat den Rohkanal von QMK/VIA: Interface mit Usage Page
  `0xFF60`, Usage `0x61`, 32 Byte rein und raus, am Gerät gelesen. Die
  udev-Regel `70-sharkoon-via.rules` gibt bereits Zugriff.
- Das VIA-Protokoll ist offen dokumentiert (QMK-Quelltext, `via.h`). Für die
  Beleuchtung gibt es fertige Kommandos: `id_custom_set_value` /
  `id_custom_get_value` mit dem Kanal der RGB-Matrix für Helligkeit, Effekt,
  Tempo und Farbe, dazu `id_custom_save`.
- Der Zustand ist **lesbar**, wie bei der Maus. Gesperrt werden muss
  `id_bootloader_jump`.
- Offen: welche Effekte die Firmware der SGK50 S3 mitbringt. Die Liste lässt
  sich aus der VIA-Definition der Tastatur lesen (JSON, in VIA hinterlegt).
- Einzeltasten-Farben gehen über VIA nicht, nur über eine Firmware mit
  OpenRGB-Erweiterung. Nicht vorgesehen.

## 2. Mainboard MSI MPG B650 EDGE WIFI (MS-7E10, `1462:7E10`)

**Aufwand: klein bis mittel.** Steuert die Onboard-Beleuchtung und die
ARGB-Lüfter an den Board-Anschlüssen.

- Der vorhandene Treiber ist für die 185-Byte-Generation geschrieben
  (MS-7C56). Das B650 EDGE hat am Gerät gelesen **dieselben Berichte**:
  Feature `0x52` mit 185 Byte, `0x53` mit 725 Byte für den Direktmodus.
- Zu tun: Kennung `7E10` aufnehmen und die **Zonenbelegung** prüfen. Die
  Lage der Zonen im Block hängt vom Board ab (JRGB, JRAINBOW, JARGB,
  Onboard). Vorgehen wie bei der Maus: Bericht `0x52` lesen, in Mystic Light
  unter Windows oder per OpenRGB eine Zone ändern, vergleichen.
- Warnung aus dem Projektstand gilt weiter: **Byte 184 bleibt null**, sonst
  Flash-Schreibvorgang mit Risiko.
- Lüfter: hängen sie an den ARGB-Anschlüssen des Boards, kommen sie damit
  automatisch mit. Hängen sie an einem eigenen Lüfter-Controller, siehe
  Punkt 4.

## 3. Autostart, Hintergrund und Startprofil

**Aufwand: mittel.**

- Schalter in der Oberfläche „Mit der Anmeldung starten“. Umsetzung als
  XDG-Autostart-Eintrag (`~/.config/autostart/urblightning.desktop`). Kein
  systemd-Dienst: mit Linger startet `default.target` nur beim Booten, nicht
  pro Anmeldung.
- Start im Hintergrund: Aufrufschalter `--hidden`, Fenster bleibt zu, nur das
  Symbol in der Leiste. Die Leiste gibt es schon.
- Startprofil: Auswahl in den Einstellungen (`active_profile` existiert
  bereits in `AppSettings`).
- Arbeitsprofil selbsttätig sichern, damit „Zuletzt verwendet“ einen
  Neustart übersteht. Heute wird nur auf Anforderung gespeichert. Dabei auch
  die gemerkte Farbe der Maus für Statisch und Atmen ablegen.

## 4. Brücke zu OpenRGB: Grafikkarte, RAM, übrige Geräte

**Aufwand: mittel.** Deckt zugleich einen großen Teil von Punkt 6 ab.

- Grafikkarte GeForce RTX 4070 und RAM werden über den SMBus angesteuert
  (`i2c_piix4` ist geladen, `/dev/i2c-*` vorhanden). Das beherrscht OpenRGB
  bereits für sehr viele Modelle, die Protokolle nachzubauen wäre aufwendig
  und ungetestet riskant.
- Weg: OpenRGB als Server laufen lassen (`openrgb --server`, Port 6742) und
  über sein offenes SDK-Protokoll ansprechen. Jedes dort erkannte Gerät
  erscheint in urblightning als eigenes Gerät mit Direktmodus.
- Vorgesehen ist das schon: Einstellung `openrgb_bridge`, `DeviceId::from_raw`
  für Geräte ohne eigene USB-Kennung.
- Offen: genaues Modell der RTX 4070 (Hersteller der Karte) und der RAM-Riegel.
  Lässt sich in OpenRGB ablesen.
- Doppelbelegung vermeiden: Geräte mit eigenem Treiber in urblightning
  (Board, Mäuse, Tastatur) in OpenRGB ausblenden oder hier überspringen.

## 5. Selbsttätige Aktualisierung

**Aufwand: mittel bis groß.** Hängt davon ab, woher Aktualisierungen kommen.

- Tauri bringt ein Update-Modul mit (`tauri-plugin-updater`). Es braucht
  signierte Pakete an einer festen Adresse, praktisch Releases in einem
  eigenen Fork auf GitHub mit einem Ablauf, der baut und signiert. Den gibt es
  noch nicht, AppImage und Debian-Paket sind nur vorbereitet.
- Einfachere Alternative für den eigenen Rechner: Knopf „Aktualisieren“, der
  `git pull`, Bau und `packaging/desktop/install.sh` anstößt.
- Entscheidung nötig: eigener Fork auf GitHub ja oder nein, und ob Niklas'
  Repo die Quelle bleiben soll.

## 6. Möglichst viele gängige RGB-Geräte

**Aufwand: groß, nicht testbar.**

- Der größte Teil ist mit Punkt 4 erledigt: was OpenRGB kann, kann dann auch
  urblightning.
- Eigene Treiber für Geräte, die nicht hier stehen, sind gefährlich: ohne
  Hardware lässt sich nicht prüfen, ob ein Paket das Gerät beschädigt. Bei
  Trust ist belegt, dass Hersteller USB-Kennungen für verschiedene Firmware
  wiederverwenden. Eigene Treiber deshalb nur mit gesicherter Quelle
  (Herstellersoftware, offene Spezifikation) und nur lesend, bis jemand mit
  dem Gerät testet.

## 7. 3D-Anordnung und eigene raumübergreifende Effekte

**Aufwand: sehr groß.** Das eigentliche Ziel: Effekte, die durch das ganze
Gehäuse laufen, etwa ein Farbwechsel von Lüfter 3 oben rechts über Lüfter 1
zu Lüfter 2.

- **Anordnung:** Jede Zone, bei Streifen und Lüftern jede Leuchtdiode, bekommt
  eine Position im Raum. Editor mit 3D-Ansicht des Gehäuses, Zonen werden
  platziert und gedreht. Lüfter als Ring mit bekannter LED-Zahl.
- **Effektmaschine:** Die räumlichen Effekte (`animations/spatial.rs`) rechnen
  heute entlang einer Kette. Sie müssten im Raum rechnen, aus der Position
  jeder Leuchtdiode. Danach sind Wellen in beliebiger Richtung, Kugeln, die
  sich ausbreiten, und Ähnliches möglich.
- **Zeitleiste:** Eigene Effekte aus Schlüsselbildern mit Farben und Zeiten.
- **Voraussetzung:** Geräte mit Direktmodus. Board (Punkt 2) und
  OpenRGB-Geräte (Punkt 4) können das, die Mäuse nicht: jedes Bild wäre dort
  ein Schreibvorgang im Dauerspeicher. Sie bleiben bei Firmware-Effekten.
- Speichern in Profilen (Anordnung gehört zum Rechner, Effekte zum Profil).

## Kleinere offene Punkte

- Akkustand der SGM50W in der Oberfläche. Das Kommando ist bekannt.
- DPI-Stufen der SGM50W: Kodierung klären, dann DPI und Abfragerate anbieten.
- PDF-Fassungen der Doku erzeugen (`docs/build-pdf.sh`).
