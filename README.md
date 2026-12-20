# urblightning

RGB-Beleuchtungsverwaltung fuer Linux. Steuert Mainboard und Peripherie ueber
eine gemeinsame Oberflaeche, ohne Herstellersoftware und ohne Windows.

Geschrieben in Rust mit Tauri. Die Oberflaeche kommt ohne Rahmenwerk aus.

## Unterstuetzte Geraete

| Geraet | USB-Kennung | Stand |
| --- | --- | --- |
| MSI MPG B550 Gaming Plus (MS-7C56) | `1462:7C56` | vier Zonen, Firmware-Effekte und Direktmodus |
| MSI MPG B650 EDGE WIFI (MS-7E10) | `1462:7E10` | Platine und zwei ARGB-Anschluesse, Firmware-Effekte und Direktmodus |
| RGB-Speicherriegel mit ENE-Baustein | SMBus | als Zonen des Mainboards, Firmware-Effekte und Direktmodus |
| Trust GXT 871 ZORA | `145F:0348` | Firmware-Effekte und Direktmodus, 126 Leuchtstellen |
| Trust GXT 923 YBAR | `145F:030F` | fuenf Firmware-Effekte, dazu DPI-Stufen und Abfragerate |
| Sharkoon SKILLER SGM50W | `260D:1125` | sieben Firmware-Effekte, liest ihren Zustand, Beleuchtungstaste wird mitverfolgt |
| Sharkoon SKILLER SGK50 S3 | `3555:3663` | 46 Firmware-Effekte ueber VIA, liest ihren Zustand |
| Razer Mamba Elite | `1532:006C` | sechs Firmware-Effekte und Direktmodus, vier Zonen mit zwanzig Punkten |

Angesteuert wird davon nur, was in der Geraeteauswahl angekreuzt ist, siehe
[Meine Geraete](#meine-geraete). Weitere Geraete lassen sich ergaenzen. Ein
neuer Treiber braucht ein Modul und einen Eintrag in der Treiberliste, sonst
nichts. Der Ablauf steht in [docs/architektur.html](docs/architektur.html).

## Bildschirmfotos

![Uebersicht](docs/bilder/uebersicht.png)

Sammelansicht: ein Effekt fuer alle Geraete gleichzeitig.

![Zoneneditor](docs/bilder/zone-editor.png)

Einzelne Zone, hier das Tastenfeld. Die Punkte an den Effekten zeigen, dass die
Firmware sie selbst rechnet. Statt eines freien Farbwaehlers erscheint die feste
Farbliste der Tastatur, weil ihre Firmware nur diese sieben Farben kennt.

Helles und dunkles Design, umschaltbar oben rechts. Die Wahl bleibt gespeichert,
ohne eigene Wahl folgt die Anwendung der Einstellung des Systems.

## Einrichtung

### Voraussetzungen

Arch Linux oder abgeleitet. Fuer andere Verteilungen heissen die Pakete anders.

```bash
sudo pacman -S rust nodejs npm webkit2gtk-4.1 gtk3 libayatana-appindicator \
               librsvg base-devel hidapi
```

Unter Fedora, auch Nobara, fehlen zum Bauen meist nur diese beiden:

```bash
sudo dnf install libayatana-appindicator-gtk3-devel librsvg2-devel
```

Mit NVIDIA-Treiber meldet WebKitGTK `Failed to create GBM buffer`, und das
Fenster kann leer bleiben. urblightning setzt deshalb beim Start selbst
`WEBKIT_DISABLE_DMABUF_RENDERER=1`, wenn der NVIDIA-Treiber geladen ist.
Unter Wayland laeuft das Fenster dann ausserdem ueber X11
(`GDK_BACKEND=x11`): sonst zeichnet GTK die Fensterleiste selbst, und deren
Knoepfe reagierten im Fenstermodus nicht. Beides laesst sich durch eigene
Vorgaben der Variablen uebersteuern.

### Geraeteberechtigungen

Ohne diesen Schritt gehoeren die Geraeteknoten dem Systemverwalter und
urblightning findet nichts. Einmalig ausfuehren:

```bash
sudo packaging/udev/install.sh
```

Die Regeln setzen keine feste Gruppe, sondern lassen systemd eine
Zugriffsliste fuer den angemeldeten Nutzer anlegen. Der Zugriff verschwindet
damit wieder mit der Abmeldung. Fuer die Speicherriegel gehoert dazu auch
`/dev/i2c-*`, dieselbe Regel bringt OpenRGB mit.

### Bauen und starten

```bash
npm --prefix ui install
npm --prefix ui run build
cargo run -p urblightning
```

Waehrend der Entwicklung mit selbsttaetigem Neuladen der Oberflaeche in einer
zweiten Sitzung `npm --prefix ui run dev` starten und dann `cargo run -p
urblightning`. Ein Build ohne das Merkmal `custom-protocol` sucht die
Oberflaeche beim Entwicklungsserver, statt sie einzubetten.

### In das Anwendungsmenue eintragen

```bash
packaging/desktop/install.sh              # Menueeintrag und Symbole
packaging/desktop/install.sh --desktop    # zusaetzlich auf die Arbeitsflaeche
```

Schreibt ausschliesslich unterhalb von `~/.local`, braucht also keine
Systemverwalterrechte. Danach laesst sich urblightning aus dem Menue starten
oder im Terminal einfach mit `urblightning` aufrufen.

Das Skript kopiert das gebaute Programm mit. **Nach jedem Neubauen muss es
erneut laufen**, sonst startet der Menueeintrag weiterhin den alten Stand.

### Nachsehen, was gefunden wird

```bash
cargo run -p urb-drivers --example probe
```

Zeigt alle HID-Schnittstellen der bekannten Hersteller, ob sie sich oeffnen
lassen und welche Geraete daraus geworden sind. Erster Anlaufpunkt, wenn etwas
fehlt.

## Bedienung

### Meine Geraete

urblightning steuert nur an, was in der Geraeteauswahl steht. Die Erkennung
schlaegt vor, entscheidet aber nicht: ein gefundenes, aber nicht ausgewaehltes
Geraet wird nicht einmal geoeffnet und bekommt deshalb auch beim Beenden
keinen Abschlusszustand geschrieben.

Die Auswahl steht links unter der Geraeteliste und in den Einstellungen unter
&bdquo;Meine Geraete&ldquo;. Dort stehen alle bekannten Modelle, markiert ist,
was gerade gefunden wird. Ein Geraet, das noch nicht angesteckt ist, laesst
sich vormerken. Nach dem Uebernehmen werden die Geraete sofort neu gesucht,
ein Neustart ist nicht noetig.

Solange niemand ausgewaehlt hat, gilt wie frueher alles, was gefunden wird.
Die Oberflaeche bittet dann einmal um die Auswahl.

### Zonen und Effekte

Links stehen die Geraete mit ihren Zonen, rechts der Editor. Eine Zone
anklicken, Effekt waehlen, Farbe und Regler setzen. Die Aenderung geht sofort
auf die Hardware.

Der Schalter oben rechts stellt alle Geraete gemeinsam ein. Die zuvor
eingestellten Einzeleffekte bleiben dabei erhalten und gelten wieder, sobald der
Schalter zurueckgenommen wird.

„Alles aus“ schaltet die Beleuchtung aller Geraete ab und heisst danach
„Alles an“. Der zweite Klick bringt den vorherigen Zustand zurueck. Der Eintrag
„Beleuchtung aus/an“ im Menue des Leistensymbols tut dasselbe.

### Firmware oder Anwendung

Ein Punkt an einem Effekt bedeutet, dass das Geraet ihn selbst rechnet. Solche
Effekte laufen weiter, wenn urblightning beendet wird. Alle uebrigen werden von
der Anwendung gerechnet und enden mit ihr. Eine Ausnahme sind unbewegte
Effekte im Direktmodus, etwa der stehende Regenbogen: sie werden genau einmal
geschrieben und bleiben danach stehen, auch ohne laufende Anwendung.

Die Wahl faellt selbsttaetig: kann die Firmware alle Effekte eines Geraets, wird
sie verwendet. Sonst uebernimmt die Anwendung das ganze Geraet, weil der
Direktmodus bei dieser Hardware nicht einzelne Zonen betrifft, sondern immer
den gesamten Baustein.

Geraete ohne Direktmodus, also die beiden aelteren Maeuse, bieten nur die
Effekte ihrer Firmware an. Alles andere wuerde stillschweigend durch einen
Ersatz getauscht.

### Eigenheiten der Trust-Maus

Die Maus gibt ihren Zustand nicht heraus und nimmt Aenderungen nur als ganzes
Profil entgegen. urblightning fuehrt es deshalb selbst. Damit dabei nichts
verlorengeht, sind DPI-Stufen und Abfragerate hier einstellbar.

Jede Aenderung landet in ihrem Dauerspeicher. Der Treiber sammelt deshalb und
schreibt erst nach einer kurzen Pause: ein kompletter Reglerzug erzeugt genau
einen Schreibvorgang statt Dutzender. Selbst gerechnete Effekte gibt es auf
diesem Geraet aus demselben Grund nicht, nur die fuenf ihrer Firmware.

### Eigenheiten der Sharkoon-Maus

Die SGM50W gibt ihren Zustand heraus. urblightning liest beim Start, was sie
gerade zeigt, und schreibt danach nur ihren Beleuchtungsblock. DPI-Stufen,
Tastenbelegung und Abfragerate bleiben unberuehrt.

- Jede Aenderung landet in ihrem Dauerspeicher, einen fluechtigen Weg gibt es
  nicht. Wie bei der Trust-Maus wird erst nach einer kurzen Pause geschrieben.
- Im Funkbetrieb schlaeft sie nach wenigen Sekunden ein. Eine Aenderung wartet
  dann, bis sie bewegt wird.
- Die Beleuchtungstaste an der Unterseite schaltet von sich aus nur
  Farbwechsel, Farbatmen, Welle und Regenbogen durch. Solange urblightning
  laeuft, kommen Statisch und Atmen dazu, und die Oberflaeche springt mit.
  Wird urblightning beendet, waehrend Statisch oder Atmen eingestellt ist,
  wechselt die Maus auf Farbwechsel, damit ihre Taste weiter funktioniert. Die
  eigene Farbe bleibt dafuer in einem gespeicherten Profil erhalten.
- Den Schiebeschalter fuer das Licht meldet die Maus nicht, die Ladestation
  ist nicht ansteuerbar.
- Die Farben werden fuer die Leuchtdioden umgerechnet. Grau und Braun gibt es
  auf ihnen trotzdem nicht, sie erscheinen als schwaches Weiss und Orange.

### Eigenheiten der Razer-Maus

Die Mamba Elite hat zwanzig Leuchtstellen in vier Zonen: Mausrad, Logo und je
neun Punkte an den Flanken. Jede Zone nimmt einen eigenen Effekt an.

- Anders als bei den beiden aelteren Maeusen landet eine Aenderung **nicht**
  im Dauerspeicher. Geschrieben wird fluechtig, gesammelt werden muss deshalb
  nichts, und selbst gerechnete Effekte sind unbedenklich. &bdquo;In das
  Geraet schreiben&ldquo; legt den Zustand auf Wunsch dauerhaft ab.
- Der **Regenbogen** ist Razers eigene Welle: ein Farbkreis, der ueber alle
  zwanzig Punkte laeuft. Sie laeuft in der Firmware und damit weiter, auch
  wenn urblightning beendet wird.
- **Regenbogen stehend** zeigt denselben Farbkreis, aber ohne Bewegung. Den
  kennt die Firmware nicht, ihre Welle laeuft immer. urblightning rechnet ihn
  deshalb und schreibt genau ein Bild. Danach steht die Maus still und die
  Anwendung ruht; das Bild haelt sich auch ohne sie, solange die Maus Strom
  hat. Jede Zone zeigt dabei einen vollen Farbkreis, beide Flanken also je
  einen, so wie auf Razers eigenen Aufnahmen der Maus. Mit der Laufrichtung
  lassen sich die Flanken gegeneinander spiegeln.
- Beim Beenden stellt urblightning Razers Welle ein, damit die Maus nicht auf
  dem Standbild eines bewegten Effekts stehen bleibt. Ein stehendes Bild
  bleibt dagegen unberuehrt, es war ja so gewollt.
- Die **Welle** von urblightning verlaeuft zwischen zwei gewaehlten Farben.
  Die kennt die Firmware nicht, sie wird gerechnet und endet mit der
  Anwendung.
- Ihren eingestellten Effekt gibt die Maus nicht heraus, nur die Helligkeit.
  urblightning fuehrt ihn deshalb selbst.
- DPI-Stufen und Tastenbelegung bleiben unberuehrt, so wie Synapse sie
  hinterlassen hat.

### Eigenheiten der Sharkoon-Tastatur

Die SGK50 S3 laeuft mit QMK und wird ueber dasselbe Protokoll gesteuert wie
von VIA. VIA darf dabei gleichzeitig offen sein.

- Alle 46 Effekte ihrer Firmware stehen als Kacheln zur Auswahl, darunter ein
  Effekt, den VIA nicht anbietet: nur WASD und die Pfeiltasten leuchten.
- Aenderungen gehen nur in ihren Arbeitsspeicher. „In das Geraet schreiben“
  legt sie dauerhaft ab, wie „Save“ in VIA.
- Sie kennt nur eine Farbe. Effekte mit mehreren Farben rechnen die weiteren
  selbst aus ihr, einzelne Tasten lassen sich nicht faerben.
- Stellt man die Beleuchtung mit Fn-Kuerzeln an der Tastatur um, springt die
  Oberflaeche mit.

### Eigenheiten des Mainboards und der Speicherriegel

- Beim B650 EDGE stehen JPIPE1 (die Platinenbeleuchtung), JRAINBOW1 und
  JRAINBOW2 zur Wahl. Die 12-Volt-Header JRGB1 und JRGB2 sind am Zielrechner
  nicht belegt und werden nicht angeboten.
- Wie viele LEDs an einem ARGB-Anschluss haengen, kann das Board nicht
  messen. Die Zahl wird in der Zone eingegeben und im Profil gespeichert. Ist
  sie zu klein, bleibt der Rest des Streifens dunkel.
- Die Speicherriegel erscheinen als „RAM 1“ und „RAM 2“ unter dem Mainboard.
  Sie haengen am SMBus und nicht am USB. Nach dem Einschalten verteilt
  urblightning sie selbst auf ihre Adressen, OpenRGB ist dafuer nicht noetig.
- Gerechnete Effekte auf den Riegeln sind langsam: ein Bild fuer einen Riegel
  braucht am SMBus rund 16 Millisekunden.
- Kein zweites Programm sollte die Riegel gleichzeitig beschreiben, etwa ein
  OpenRGB-Profil beim Anmelden. Die Zugriffe stoeren sich gegenseitig.

### Eigenheiten der Trust-Tastatur

Die GXT 871 hat drei Eigenschaften, die in der Oberflaeche sichtbar werden:

- Ihre Firmware speichert zu einem Effekt keinen Farbwert, sondern nur einen
  Platz in einer eingebauten Liste von sieben Farben. Die Oberflaeche zeigt
  deshalb diese sieben Farben zur Auswahl, statt eine freie Wahl anzubieten und
  sie hinterher still zu runden.
- Sie beantwortet keinen Lesebefehl. urblightning fuehrt ihren Zustand deshalb
  selbst. Ein Schreibvorgang setzt dabei die Sperre der Windows-Taste zurueck,
  weil sie im selben Block steht und ihr bisheriger Wert nicht ermittelbar ist.
- Ein vollstaendiges Bild an die Tastatur dauert 67 Millisekunden, begrenzt
  durch die Geschwindigkeit ihres Anschlusses. Selbst gerechnete Effekte laufen
  auf ihr deshalb mit rund fuenfzehn Bildern je Sekunde.

### Beim Start

Beim Start kommt der Zustand zurueck, der beim Beenden eingestellt war. Jede
Aenderung wird dafuer in `~/.config/urblightning/last-state.json` abgelegt,
getrennt von den gespeicherten Profilen. Gibt es noch keinen, setzt
urblightning nichts: jedes Geraet behaelt, was es gerade zeigt. Geraete, die
ihren Zustand herausgeben, erscheinen im Editor mit genau diesem Zustand.

### Einstellungen

Das Zahnrad oben rechts oeffnet die Einstellungen:

- **Mit der Anmeldung starten** legt einen Eintrag unter
  `~/.config/autostart/` an. Ob der Autostart an ist, liest die Anwendung aus
  diesem Eintrag selbst.
- **Im Hintergrund starten**: beim Start mit der Anmeldung erscheint nur das
  Symbol in der Leiste.
- **Startprofil**: ein gespeichertes Profil oder der zuletzt verwendete
  Zustand.
- **Schliessen legt die App in die Leiste**, statt sie zu beenden.
- **Meine Geraete**: welche Modelle angesteuert werden duerfen.

Es laeuft immer nur eine Instanz. Ein zweiter Start, etwa aus dem Menue,
waehrend die Anwendung im Hintergrund laeuft, oeffnet nur deren Fenster.

### Profile

Profile liegen unter `~/.config/urblightning/profiles/`. Gespeichert wird auf
Anforderung, nicht bei jeder Reglerbewegung. Ein Profil merkt sich Geraete ueber
eine Kennung aus Treiber und USB-Kennung, nicht ueber den Geraetepfad, und passt
deshalb auch dann noch, wenn ein Geraet an einem anderen Anschluss steckt.

### Dauerhaft im Geraet ablegen

Mainboard und Tastatur koennen ihre Einstellungen in den eigenen Speicher
uebernehmen. Das ist ausdruecklich anzustossen und sollte selten geschehen: der
Speicher haelt nur eine begrenzte Zahl von Schreibvorgaengen aus. Beim Mainboard
gibt es zudem Berichte ueber Geraete, deren Beleuchtung nach einem solchen
Sichern ausgefallen ist. Im Alltagsbetrieb schreibt urblightning dort
grundsaetzlich fluechtig.

Die Speicherriegel koennten ihren Zustand ebenfalls in den Flash schreiben.
Das ist gesperrt, sie behalten ihren Effekt deshalb nur bis zum Ausschalten.

Bei der Maus gibt es diese Wahl nicht: sie kennt nur den Dauerspeicher. Deshalb
sammelt der Treiber Aenderungen, statt jede einzeln zu schreiben.

## Aufbau

```
crates/urb-core       Farben, Geraete, Zonen, Effekte, Profile
crates/urb-config     Ablage auf der Platte
crates/urb-drivers    Treiber je Hersteller, HID-Transport
crates/urb-engine     Effekte rechnen, Profile umsetzen
src-tauri             Fenster, Aufrufe, Symbol in der Leiste
ui                    Oberflaeche
docs                  Dokumentation in HTML, daraus PDF
packaging/udev        Geraeteberechtigungen
tools                 Pruefskripte
```

Jeder Treiber trennt Protokoll und Transport. Das Protokollmodul fasst nur Bytes
an und laesst sich ohne die betreffende Hardware testen. Bei Geraeten ohne
veroeffentlichte Spezifikation ist das die einzige Absicherung gegen stille
Regressionen.

## Oberflaeche

Die Gestaltung stammt aus dem Baukasten
[urbdesign-basic](https://github.com/niklas-urbantke/urbdesign-basic), Theme
"Aero Plasma". Er liegt unveraendert unter `ui/src/styles/urbdesign/`, damit ein
spaeterer Abgleich moeglich bleibt. Alles Anwendungseigene steht daneben und
haelt sich an die Regel des Baukastens: keine Rohfarben, keine Primitive, keine
Stilangaben im Markup.

Nachpruefbar mit einem Befehl:

```bash
python3 tools/pruefen-oberflaeche.py
```

Geprueft werden die Farbregel, die Kurzform von `background`, Stilangaben im
Markup, unbekannte Tokens und Symbole, die im Sprite fehlen.

Der Baukasten bringt kein Sinnbild fuer Tastatur und Maus mit. Beide liegen als
Ergaenzung in `ui/src/assets/urblightning-icons.svg`, damit die uebernommene
Datei unangetastet bleibt.

## Tests

```bash
cargo test --workspace
```

Abgedeckt sind Farbrechnung, Profillogik, Ablage, beide Geraeteprotokolle auf
Byte-Ebene, alle Effekte und die Entscheidung zwischen Firmware und Direktmodus.

## Sicherheit

Bei allen Geraetefamilien fuehrt derselbe Weg, ueber den die Beleuchtung
laeuft, auch zum Ladeprogramm der Firmware. Die betreffenden Kommandos sind
namentlich gesperrt und werden bei jedem Paketaufbau geprueft. Bei der
Sharkoon-Maus lassen sich Pakete zudem nur aus einer abgeschlossenen Liste
bekannter Kommandos bauen. Bei den Speicherriegeln ist das Sichern in den
Flash gesperrt, ihre Adressen werden nur beim Verteilen nach dem Einschalten
veraendert. Bei der Razer-Maus lassen sich Berichte ebenfalls nur aus einer
abgeschlossenen Liste bauen, der Werkspruefmodus ihrer Firmware ist damit
nicht erreichbar.

Hinzu kommt die Geraeteauswahl: ein Geraet, das nicht ausgewaehlt ist, wird
nicht geoeffnet und bekommt kein einziges Byte.

Einzelheiten in [docs/protokolle/](docs/protokolle/).

## Dokumentation

| Dokument | Inhalt |
| --- | --- |
| [Aufbau](docs/architektur.html) | Schichten, Treibermuster, Effektmaschine |
| [MSI Mystic Light](docs/protokolle/msi-mystic-light.html) | Byte-Belegung des Mainboard-Protokolls, B550 und B650 EDGE |
| [ENE-Speicherriegel](docs/protokolle/ene-dram.html) | SMBus, Verteilen der Adressen, Register und Effekte |
| [Trust GXT 871 ZORA](docs/protokolle/trust-zora.html) | Tastaturprotokoll und Herkunft der Angaben |
| [Trust GXT 923 YBAR](docs/protokolle/trust-ybar.html) | Stand der Kenntnis und Weg zur Unterstuetzung |
| [Sharkoon SKILLER SGM50W](docs/protokolle/sharkoon-sgm50w.html) | Compx-Protokoll, Speicher, Tasten und Ladestation |
| [Sharkoon SKILLER SGK50 S3](docs/protokolle/sharkoon-sgk50-s3.html) | VIA auf QMK, Werte der RGB-Matrix, Effekte |
| [Razer Mamba Elite](docs/protokolle/razer-mamba-elite.html) | Erweiterte Matrix, Zonen, Bild aus zwanzig Farbwerten |
| [PROJECT_STATE.md](PROJECT_STATE.md) | Was fertig ist und was als Naechstes ansteht |

PDF-Fassungen erzeugt `docs/build-pdf.sh`.

## Lizenz

GNU General Public License, Version 3 oder spaeter (GPL-3.0-or-later).
Der vollstaendige Text steht in [LICENSE](LICENSE).

    urblightning, Verwaltung der RGB-Beleuchtung unter Linux
    Copyright (C) 2026 Niklas Urbantke

    Dieses Programm ist freie Software. Sie koennen es unter den Bedingungen
    der GNU General Public License, wie von der Free Software Foundation
    veroeffentlicht, weitergeben und/oder veraendern, entweder gemaess
    Version 3 der Lizenz oder, nach Ihrer Wahl, jeder spaeteren Version.

    Die Veroeffentlichung erfolgt in der Hoffnung, dass es Ihnen von Nutzen
    sein wird, aber OHNE IRGENDEINE GARANTIE, sogar ohne die implizite
    Garantie der MARKTREIFE oder der EIGNUNG FUER EINEN BESTIMMTEN ZWECK.
    Details in der GNU General Public License.

**Warum GPL und nicht MIT:** Die Protokollkenntnis fuer die Razer-Maus, die
MSI-Mainboards und die ENE-Speicherriegel stammt aus OpenRazer und OpenRGB,
beide unter GPL-2.0-or-later. Der Code hier ist neu geschrieben, uebernommen
sind Protokollangaben und Wertetabellen. Die GPL stellt sicher, dass dieses
Wissen offen bleibt, so wie es dorthin gekommen ist. Die Herkunft jeder
einzelnen Angabe steht in [docs/protokolle/](docs/protokolle/) und in
[NOTICE](NOTICE).

Die Wahl von Version 3 ist nicht nur Geschmack: `tao`, die Fensterschicht
unter Tauri, steht unter Apache-2.0, und die ist mit GPL-2.0 unvereinbar,
mit GPL-3.0 dagegen vertraeglich.
