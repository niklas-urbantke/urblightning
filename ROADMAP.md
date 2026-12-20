# Roadmap urblightning

Wünsche für die Weiterentwicklung. Sortiert vom einfachsten zum aufwendigsten
Vorhaben. Was erledigt ist, wandert nach `PROJECT_STATE.md`.

Stand: 29.11.2026

## Erledigt

- **Logo Glühbirne statt Blitz.** App-Symbol in allen Größen und Symbol in der
  Kopfzeile, am 13.10.2026.
- **Auf dem Rechner installiert** unter `~/.local`, mit Menüeintrag. Unter
  NVIDIA setzt die App `WEBKIT_DISABLE_DMABUF_RENDERER` beim Start selbst.
- **Autostart, Hintergrundstart und Startprofil**, am 15.10.2026. Einstellungen
  hinter dem Zahnrad, XDG-Autostart-Eintrag, `--hidden`, nur eine Instanz,
  zuletzt verwendeter Zustand in `last-state.json`.
- **Tastatur SGK50 S3 über VIA**, am 15.10.2026. Alle 46 Effekte der Firmware als
  Kacheln, Zustand lesbar, Änderungen im Arbeitsspeicher, Sichern auf Wunsch.
- **Mainboard MSI MPG B650 EDGE WIFI**, am 15.10.2026. Platine (JPIPE1),
  Grafikkarte an JRAINBOW1 und Lüfter an JRAINBOW2, Firmware-Effekte und
  Direktmodus, Streifenlänge im Profil. JRGB1/2 sind nicht belegt und
  ausgeblendet.
- **RAM T-Force Delta als Zonen des Mainboards**, am 16.10.2026. Eigener
  Treiber für den ENE-Baustein am SMBus statt der OpenRGB-Brücke,
  Firmware-Effekte und Direktmodus. Der OpenRGB-Autostart ist dafür
  abgeschaltet.
- **„Alles aus“ schaltet auch wieder an**, am 16.10.2026.
- **Aktualisierung aus dem Repository**, am 16.10.2026. Branch wählbar, Suche
  selbsttätig, Installation auf Klick mit Bau und Neustart. Releases gibt es
  keine, gezogen wird direkt aus dem Repository.
- **Geräteauswahl statt reiner Erkennung**, am 29.11.2026. Die Anwendung bringt
  einen Katalog aller bekannten Modelle mit, der Nutzer kreuzt an, was er
  besitzt. Angesteuert wird nur das; die Erkennung markiert nur noch, was
  gerade gefunden wird. Damit ist urblightning nicht mehr an die Hardware
  gebunden, auf der es entstanden ist.
- **Razer Mamba Elite**, am 29.11.2026. Vier Zonen mit zwanzig Leuchtstellen,
  sechs Firmware-Effekte und Direktmodus. Razers eigener Regenbogen über alle
  Punkte läuft in der Firmware und damit auch ohne urblightning weiter.
- **Regenbogen stehend**, am 29.11.2026. Derselbe Farbkreis ohne Bewegung,
  gerechnet und als einziges Bild geschrieben. Je Zone ein voller Farbkreis,
  auf der Maus also einer je Flanke.

## 4. Brücke zu OpenRGB: übrige Geräte

**Aufwand: mittel.** Deckt zugleich einen großen Teil von Punkt 6 ab. Am
Zielrechner derzeit ohne Bedarf: die Grafikkarte hängt an JRAINBOW1 des
Boards, der RAM hat einen eigenen Treiber.

- Weg: OpenRGB als Server laufen lassen (`openrgb --server`, Port 6742) und
  über sein offenes SDK-Protokoll ansprechen. Jedes dort erkannte Gerät
  erscheint in urblightning als eigenes Gerät mit Direktmodus.
- Vorgesehen ist das schon: Einstellung `openrgb_bridge`, `DeviceId::from_raw`
  für Geräte ohne eigene USB-Kennung.
- Doppelbelegung vermeiden: Geräte mit eigenem Treiber in urblightning
  (Board, RAM, Mäuse, Tastatur) in OpenRGB ausblenden oder hier überspringen.
  Zwei Programme am selben SMBus stören sich nachweislich.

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
- **Voraussetzung:** Geräte mit Direktmodus. Board, RAM und
  OpenRGB-Geräte (Punkt 4) können das, die Mäuse nicht: jedes Bild wäre dort
  ein Schreibvorgang im Dauerspeicher. Sie bleiben bei Firmware-Effekten.
- Speichern in Profilen (Anordnung gehört zum Rechner, Effekte zum Profil).

## Kleinere offene Punkte

- Über Zonen hinweg, also ein Farbverlauf, der von einer Flanke der Maus zur
  anderen oder gar auf das Mainboard weiterläuft, kann erst Punkt 7 rechnen.
- DPI-Stufen und Abfragerate der Mamba Elite. Die Kommandos sind in OpenRazer
  beschrieben, angeboten werden sie bewusst nicht.

- Akkustand der SGM50W in der Oberfläche. Das Kommando ist bekannt.
- Gerechnete Effekte auf dem RAM bremsen das Board, der SMBus braucht rund
  16 ms je Riegel und Bild. Eigener Faden für die Riegel.
- Nach einem Kaltstart prüfen, ob urblightning die Riegel ohne OpenRGB selbst
  verteilt.
- DPI-Stufen der SGM50W: Kodierung klären, dann DPI und Abfragerate anbieten.
- PDF-Fassungen der Doku erzeugen (`docs/build-pdf.sh`).
