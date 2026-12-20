# Projektstand urblightning

Diese Datei ist die Wahrheit ueber den Stand des Projekts. Sie wird bei jeder
Aenderung mitgefuehrt. Wer neu dazukommt, braucht ausser diesem Repo nichts.

Stand: 29.11.2026. Alle Geraete beider Rechner werden angesteuert und sind an
der Hardware geprueft.

Zwei Rechner: der erste mit Arch Linux, MSI MPG B550 Gaming Plus, Tastatur
Trust GXT 871 ZORA und seit dem 29.11.2026 der Maus Razer Mamba Elite anstelle
der Trust GXT 923 YBAR. Der zweite mit Fedora (Nobara) und NVIDIA-Grafik: Maus
Sharkoon SKILLER SGM50W, Tastatur SGK50 S3, Mainboard MSI MPG B650 EDGE WIFI
und RGB-Speicherriegel T-Force Delta.

Seit dem 29.11.2026 ist die Anwendung nicht mehr an diese Hardware gebunden:
sie bringt einen Katalog aller bekannten Modelle mit, und der Nutzer kreuzt an,
was er besitzt. Siehe „Welche Geraete angesteuert werden“.

## Was das Projekt ist

Eine Verwaltung der RGB-Beleuchtung unter Linux. Entstanden fuer einen
konkreten Rechner, inzwischen fuer jeden, dessen Geraete im Katalog stehen:
der Nutzer waehlt aus, was er besitzt. Geschrieben in Rust mit Tauri,
Oberflaeche als Webtechnik ohne Rahmenwerk.

## Zielrechner

| Bauteil | Bezeichnung | USB-Kennung | Stand |
| --- | --- | --- | --- |
| Mainboard | MSI MPG B550 Gaming Plus (MS-7C56) | 1462:7C56 | angesteuert, vier Zonen |
| Tastatur | Trust GXT 871 ZORA | 145F:0348 | angesteuert, nur schreibend |
| Maus | Trust GXT 923 YBAR | 145F:030F | angesteuert, urblightning fuehrt ihr Profil, nicht mehr angeschlossen |
| Maus | Razer Mamba Elite | 1532:006C | angesteuert, vier Zonen mit 20 Punkten |
| Grafikkarte | AMD Radeon RX 9060 XT (Navi 44) | PCI 2d:00.0 | keine Beleuchtung |
| Maus (zweiter Rechner) | Sharkoon SKILLER SGM50W | 260D:1125 | angesteuert, liest ihren Zustand, Taste wird mitverfolgt |
| Tastatur (zweiter Rechner) | Sharkoon SKILLER SGK50 S3 | 3555:3663 | angesteuert ueber VIA, 46 Effekte |
| Ladestation der SGM50W | ohne Bezeichnung | keine | nicht am USB, nicht ansteuerbar |
| Mainboard (zweiter Rechner) | MSI MPG B650 EDGE WIFI (MS-7E10) | 1462:7E10 | angesteuert, JPIPE1, JRAINBOW1, JRAINBOW2 |
| Arbeitsspeicher (zweiter Rechner) | T-Force Delta, 2 Riegel, ENE AUDA0-E6K5-0101 | SMBus 0x71, 0x73 | angesteuert als Zonen des Mainboards |
| Grafikkarte (zweiter Rechner) | KFA2 GeForce RTX 4070 | PCI | Beleuchtung haengt an JRAINBOW1 des Boards |
| Luefter (zweiter Rechner) | Arctic Freezer 3 240, Arctic P12 | keine | haengen an JRAINBOW2, 71 LEDs eingestellt |

Betriebssystem Arch Linux, Kernel 7.2, KDE auf X11. Drei Bildschirme, die
Anwendung startet nicht zwangslaeufig auf dem Hauptbildschirm.

Am 10.09.2026 an der Hardware geprueft:

- Alle drei Geraete werden erkannt und geoeffnet.
- Ein Effektwechsel laeuft fehlerfrei durch Board und Tastatur.
- Der Direktmodus des Boards laeuft ebenfalls: Funkeln kennt seine Firmware
  nicht, der Effekt wird also gerechnet und als Einzel-LED-Pakete geschrieben.
  Ueber Minuten kein Fehler, rund 0,2 Prozent Prozessorlast.

**Vom Nutzer bestaetigt: Effekte und Farben stimmen an der Hardware.** Damit ist
die Kette von der Oberflaeche bis zur Leuchtdiode fuer Mainboard und Tastatur
vollstaendig geprueft.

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
- Seit 15.10.2026 gibt es je Board ein Profil (`BoardProfile` in
  `msi/protocol.rs`): Zonen, Onboard-Punkte, Punkte an JPIPE1, Zahl der
  12-Volt-Header. Danach richtet sich die Lage im Direktmodus.
- **B650 EDGE:** Platinenbeleuchtung an JPIPE1 (Byte 11, 6 Punkte), keine
  Onboard-Punkte, zwei 12-Volt-Header (JRGB2 bei 174). Der Onboard-Block ist
  trotzdem Taktgeber und folgt JPIPE1 und JRGB. JRGB1/2 sind am Zielrechner
  nicht belegt und werden nicht angeboten. Im Direktmodus: JPIPE1 0 bis 5,
  JRGB 6 und 7, JRAINBOW1 ab 8, JRAINBOW2 ab 48.
- Die Kopplung der Header an den Onboard-Block (`0x87` im Kennzeichenbyte)
  wird beim Einstellen einer Zone geloest, sonst bleiben JRAINBOW1/2 auf dessen
  Effekt.
- Streifen ueber 40 LEDs bekommen im Direktmodus eigene Pakete (`0x53`, drittes
  Byte `0x04`, viertes die Headernummer), 13 ms Pause dazwischen.

### ENE-Speicherriegel

**Angesteuert** seit 16.10.2026, an der Hardware geprueft. Vollstaendige
Angaben in `docs/protokolle/ene-dram.html`, Code in `crates/urb-drivers/src/ene/`.

- SMBus ueber `/dev/i2c-*` (`I2C_SMBUS`), Bus `SMBus PIIX4 adapter port 0`.
  Zugriff ueber die udev-Regel, dieselbe bringt OpenRGB mit.
- Eigener 16-Bit-Registerraum: Adresse als Wort an Befehl `0x00`, Bytes
  vertauscht, dann `0x81` lesen, `0x01` schreiben, `0x03` Block bis 3 Byte.
- Nach dem Einschalten alle Riegel an `0x77`. Verteilt werden sie wie bei
  OpenRGB je Steckplatz ueber `0x80F8`/`0x80F9`. Am Zielrechner landen sie an
  `0x71` und `0x73`. Das selbst Verteilen ist noch nicht nach einem Neustart
  ohne OpenRGB beobachtet.
- Angesteuert wird nur die bestaetigte Kennung `AUDA0-E6K5-0101`. Farben in
  der Reihenfolge Rot, Blau, Gruen, Direktmodus `0x8100`, Effekte `0x8160`.
- **Gesperrt:** `0xAA` im Uebernahmeregister `0x80A0`, das sichert in den Flash.
- Die Riegel sind Zonen des Mainboards ("RAM 1", "RAM 2"), hinter dessen
  eigenen Zonen, damit deren Nummern im Profil stabil bleiben. Ein Bild je
  Riegel kostet rund 16 ms, gleiche Bilder werden uebersprungen.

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

**Am Geraet gemessen und deshalb entscheidend:**

- **Die Tastatur beantwortet keinen einzigen Lesebefehl.** Getestet wurden alle
  Report-Kennungen von 0x01 bis 0x08 in neun verschiedenen Laengen, mit und ohne
  vorangehende Anforderung, dazu der Weg ueber den Eingabebericht. Jeder Versuch
  wird vom Geraet abgewiesen. Ein Lesen-Aendern-Schreiben ist unmoeglich, der
  Zustand wird als Schattenkopie im Prozess gefuehrt.
- Als Nebenwirkung setzt jeder Schreibvorgang die Sperre der Windows-Taste
  zurueck: sie steht im selben Block, und ihr bisheriger Wert ist nicht
  ermittelbar.
- Schreiben funktioniert dagegen zuverlaessig, zweihundert Pakete am Stueck ohne
  Fehler. Ein abgewiesener Lesebefehl blockiert den Schreibweg nicht.
- Das Geraet quittiert jedes Kommando mit neun Byte auf dem Eingabeendpunkt:
  `04 07 <kommando> <argument> 00 00 01 f0 00`. Das ist die einzige Rueckmeldung
  ueberhaupt und wird zur Erkennung verwendet.
- Ein vollstaendiges Paket dauert 67 Millisekunden, weil der gesamte Verkehr
  ueber den Steuerendpunkt bei voller Geschwindigkeit mit acht Byte je Paket
  laeuft. Selbst gerechnete Effekte laufen deshalb mit knapp fuenfzehn Bildern
  je Sekunde.
- Geoeffnet werden muss ueber die Interfacenummer 1. Ein Oeffnen allein ueber
  die USB-Kennung landet auf Interface 0, wo jeder Schreibversuch scheitert.

**Gesperrt und niemals zu senden:** `0x30` wechselt in das Ladeprogramm, `0x32`
schreibt Firmware-Bloecke, `0x01` mit Argument `0xFF` setzt ueber das
Ladeprogramm zurueck. Die Sperre steht in
`crates/urb-drivers/src/trust/keyboard/protocol.rs` und wird zur Laufzeit
geprueft.

### Trust GXT 923 YBAR

**Angesteuert.** urblightning fuehrt ihr Profil vollstaendig, einschliesslich
DPI-Stufen und Abfragerate.

Gewonnen aus der Herstellersoftware, anders als bei der Tastatur aber aus dem
Maschinencode: das Programm ist nativ geschrieben, nicht in JavaScript. Die
vollstaendigen Angaben stehen in `docs/protokolle/trust-ybar.html`.

- Interface 2, Sammlung Usage Page `0xFF01` Usage `0x01`, Berichte ohne Kennung
- Zwei Stufen: acht Byte Feature-Report als Kopf
  (`[Kommando, Argument, 0,0,0,0, Laenge niederwertig, Laenge hoeherwertig]`),
  danach die Nutzdaten in 64-Byte-Paketen ueber den Ausgangsendpunkt
- Nach jedem Paket 20 Millisekunden Pause
- Sechs Kommandos: `0x00` Leerlauf, `0x01` Profil waehlen, `0x02` Profilblock,
  `0x04` Makroblock, `0x08` uebernehmen, `0x0E` entsperren
- Beleuchtung im Profilblock: Effektnummer bei `0x0F`, dazu fuenf Eintraege zu
  je sechs Byte ab `0x40`, Aufbau
  `[Farbherkunft, Helligkeit, Tempo, Rot, Gruen, Blau]`
- Fuenf Effekte: 0 Aus, 1 Pulse, 2 Static, 3 Breathing, 4 Stream Breathing.
  Nummern darueber gehoeren anderen Modellen und duerfen nicht gesendet werden
- Freie Farbwerte, keine feste Auswahl wie bei der Tastatur
- In der Software gibt es keine Firmware-Kommandos, belegt durch drei
  unabhaengige Pruefungen

**Warum urblightning ihr Profil fuehren muss:** Es gibt keinen fluechtigen
Schreibweg. Jede Aenderung schreibt den kompletten 512-Byte-Profilblock in den
Dauerspeicher, und lesen laesst er sich nicht. Wer die Beleuchtung aendert,
schreibt zwangslaeufig auch DPI-Stufen und Tastenbelegung mit. Damit dabei
nichts verlorengeht, sind DPI-Stufen und Abfragerate in der Oberflaeche
einstellbar. Die Tastenbelegung bleibt auf den Werten des Herstellers.

Zwei Regeln ergeben sich daraus:

- **Keine gerechneten Effekte auf diesem Geraet.** Jedes Bild waere ein
  Schreibvorgang im Dauerspeicher. Es laufen nur die fuenf Effekte der Firmware.
- **Aenderungen werden gesammelt.** Ein vollstaendiger Schreibvorgang dauert
  rund eine halbe Sekunde. Der Treiber wartet siebenhundert Millisekunden Ruhe
  ab, bevor er schreibt. Gemessen: ein kompletter Reglerzug erzeugt genau einen
  Schreibvorgang statt Dutzender.

Am 11.09.2026 an der Hardware geprueft: die vollstaendige Abfolge aus
Entsperren, Vorlauf, Profilwahl, acht Datenpaketen und Uebernehmen laeuft ohne
eine einzige Ablehnung durch.

### Sharkoon SKILLER SGM50W

**Angesteuert**, am 13.10.2026 an der Hardware geprueft. Vollstaendige Angaben
in `docs/protokolle/sharkoon-sgm50w.html`.

Gewonnen aus dem Firmware-Aktualisierungswerkzeug des Herstellers, einer
.NET-Anwendung, die sich in lesbaren Quelltext zurueckuebersetzen liess. Eine
Konfigurationssoftware gibt es nicht. Der Baustein ist ein Compx CX52850, und
die Belegung des Speichers ist die der Compx-Referenz, belegt durch drei
unabhaengige Werkzeuge fuer andere Marken und durch stimmende Pruefsummen.

- Interface 1, Anfrage Feature-Report `0x08`, Antwort Eingabebericht `0x09`,
  je 17 Byte: `[Kennung, Kommando, Status, Adresse hoch, Adresse niedrig,
  Laenge, zehn Daten, Pruefsumme]`, Pruefsumme `0x55` minus Summe
- Kommandos: `0x03` Verbindung, `0x04` Ladestand, `0x07` Speicher schreiben,
  `0x08` Speicher lesen. Ungefragt kommt `0x0A`, wenn die Beleuchtungstaste
  gedrueckt wird
- **Gesperrt:** `0x0D` Neustart ins Ladeprogramm, `0x09` Werkszustand.
  Ausserdem lassen sich Pakete nur aus einer abgeschlossenen Liste bauen
- Beleuchtung bei `0xA0`, sieben Byte: `[Modus, R, G, B, Tempo, Helligkeit,
  Pruefsumme]`. Modi 0 Fliessen, 1 Atmen, 2 Statisch, 3 Neon, 4 Aus,
  5 Lauflicht, 7 Farbatmen

**Am Geraet gemessen und deshalb entscheidend:**

- **Der Speicher laesst sich lesen.** urblightning liest beim Start den
  Beleuchtungsblock und schreibt danach nur diesen zurueck. DPI-Stufen,
  Tastenbelegung und Abfragerate muss es weder kennen noch fuehren.
- Jeder Schreibvorgang geht in den Dauerspeicher. Aenderungen aus der
  Oberflaeche werden wie bei der Trust-Maus 700 Millisekunden gesammelt.
- Im Funkbetrieb schlaeft die Maus nach wenigen Sekunden ein. Dann antwortet
  nur der Empfaenger, Speicherzugriffe bleiben unbeantwortet. Schlaeft sie
  zwischen Pruefung und Schreiben ein, gilt das nicht als Fehler, die Aenderung
  wird beim Aufwachen nachgeholt.
- **Die Beleuchtungstaste** schaltet von sich aus nur Neon, Farbatmen,
  Lauflicht und Fliessen durch und schreibt dabei feste Bloecke mit roter
  Farbe. Auf Statisch, Atmen und Aus aendert sie nichts, meldet den Druck aber
  trotzdem. urblightning verfolgt die Runde Druck fuer Druck und fuegt
  Statisch und Atmen ein, solange es laeuft. Zur Kontrolle wird der Block alle
  drei Sekunden nachgelesen. Beim Beenden geht die Maus von Statisch und Atmen
  auf Neon, damit die Taste ohne urblightning weiter wirkt.
- Den **Schiebeschalter** fuer das Licht meldet die Maus nicht.
- Die Leuchtdioden brauchen eine Gammakurve, sonst wird Rot mit kleinen
  Beimischungen rosa. Verwendet wird 2,8.

### Sharkoon SKILLER SGK50 S3

**Angesteuert**, am 15.10.2026 an der Hardware geprueft. Vollstaendige Angaben
in `docs/protokolle/sharkoon-sgk50-s3.html`.

- QMK-Firmware, gesteuert ueber VIA: Rohkanal Usage Page `0xFF60`, 32 Byte,
  Kommandos `0x01` Version, `0x07` setzen, `0x08` lesen, `0x09` sichern.
  **Gesperrt:** `0x06` Belegung zuruecksetzen, `0x0A` Speicher loeschen,
  `0x0B` Ladeprogramm. Nur der Kanal der RGB-Matrix wird angefasst.
- Vier Werte: Helligkeit, Effekt, Tempo, Farbton und Saettigung. Alle lesbar.
  Gesetzt wird im Arbeitsspeicher, gesichert auf Wunsch.
- 46 Effekte. 0 bis 44 aus `keyboard.json` und `rgb_matrix_effects.inc`
  abgeleitet, deckungsgleich mit VIA. Nummer 45 ist ein Zusatz in Sharkoons
  Firmware, ermittelt ueber die Begrenzung einer zu grossen Nummer: nur WASD
  und Pfeiltasten leuchten.
- Neu im Kern dafuer: Geraete koennen eine eigene Effektliste melden
  (`DeviceEffect`), ein Effekt kann auf einen Eintrag daraus verweisen
  (`EffectSettings::device_effect`). Der Planer laesst den Verweis nur beim
  Geraet stehen, das ihn kennt. Die Oberflaeche zeigt dann statt der
  allgemeinen Effekte die Kacheln des Geraets.

### Razer Mamba Elite

**Angesteuert** seit 29.11.2026, am selben Tag an der Hardware geprueft.
Vollstaendige Angaben in `docs/protokolle/razer-mamba-elite.html`, Code in
`crates/urb-drivers/src/razer/`.

Hier musste nichts aus einer Herstellersoftware gewonnen werden: Razers
Protokoll ist in zwei unabhaengigen offenen Projekten beschrieben, dem
Kerneltreiber OpenRazer und der Geraetetabelle von OpenRGB. Beide stimmen fuer
dieses Modell in jedem Punkt ueberein.

- Interface 0, Usage Page `0x0001` Usage `0x0002`, Feature-Report `0x00` mit
  90 Byte. Transaktionskennung `0x1F`. Pruefsumme XOR ueber Byte 2 bis 87.
- Geschrieben wird mit `SET_REPORT`, die Quittung holt ein `GET_REPORT`.
  Dazwischen meldet die Firmware kurz „beschaeftigt“, nachgefragt wird alle
  zwei Millisekunden.
- Kommandos: Klasse `0x0F` mit `0x02` Effekt, `0x03` Bild, `0x04` Helligkeit
  setzen, `0x84` Helligkeit lesen, dazu Klasse `0x00` mit `0x81` fuer die
  Firmware-Version. Mehr laesst sich mit dem Protokollmodul nicht bauen.
- **Gesperrt:** Klasse `0x00`, Kommando `0x04` mit Argument `0x02` schaltet in
  einen Werkspruefmodus. Tastenbelegung, DPI-Stufen und Profile werden gar
  nicht erst angefasst.
- Vier Zonen mit eigenen Kennungen: Mausrad `0x01`, Logo `0x04`, linke Flanke
  `0x11` (9 Punkte), rechte Flanke `0x10` (9 Punkte). Im Bild liegen sie in
  genau dieser Reihenfolge auf den Spalten 0 bis 19.
- Razers *Wave* ist der **Regenbogen** von urblightning: ein Farbkreis ueber
  alle zwanzig Punkte. Die *Welle* von urblightning verlaeuft zwischen zwei
  Farben, die kennt die Firmware nicht und sie wird gerechnet.
- Einen **stehenden Regenbogen** kennt die Firmware ebenfalls nicht, ihre
  Welle laeuft immer. Er wird gerechnet und als ein einziges Bild geschrieben.
  Jede Zone zeigt dabei einen vollen Farbkreis, beide Flanken also je einen.
  So sieht auch Razers eigene Werbeaufnahme der Maus aus. Mit der Laufrichtung
  lassen sich die beiden Flanken gegeneinander spiegeln.
- Beim Beenden bleibt ein stehendes Bild unberuehrt, nur ein eingefrorener
  bewegter Effekt wird durch Razers Welle ersetzt. Erkennbar ist das daran,
  wie viele verschiedene Bilder seit dem Scharfschalten geschrieben wurden.
- **Entscheidender Unterschied zu den beiden aelteren Maeusen:** die
  Beleuchtung laesst sich fluechtig setzen. Gesammelt werden muss nichts, und
  gerechnete Effekte sind unbedenklich. Dauerhaft abgelegt wird nur auf
  Anweisung.
- Die Laenge der Nutzdaten eines Bildes ist bei diesem Modell die Laenge der
  Farbwerte plus fuenf; die meisten Razer-Geraete verlangen stattdessen die
  feste Laenge `0x47`. Zwanzig Farben passen in einen Bericht, ein Bild ist
  also ein Schreibvorgang. Auf seine Quittung wird nicht gewartet.
- Den eingestellten Effekt gibt die Maus nicht heraus, nur die Helligkeit. Der
  Treiber fuehrt ihn als Schattenkopie. Beim Oeffnen wird die Firmware-Version
  gelesen, das ist die Probe vor dem ersten Schreibvorgang.
- Beim Beenden bekommt sie Razers Welle, damit sie nicht auf dem Standbild
  eines gerechneten Effekts stehen bleibt.

**Am Geraet gemessen:**

- Der Steuerkanal ist Interface 0 mit Usage Page `0x0001` und Usage `0x0002`,
  wie vorhergesagt. Die uebrigen Sammlungen auf Interface 1 und 2 sind
  Tastatur, Medientasten und Systemtasten.
- Die Maus meldet Firmware 1.0 und beantwortet die Abfrage der Helligkeit je
  Zone, beim ersten Lesen vier mal 255. Damit sind Transaktionskennung und
  Pruefsumme bestaetigt.
- Statisch, die Welle, das Umstellen auf das gerechnete Bild und rund
  dreihundert Bilder am Stueck liefen ohne eine einzige Ablehnung durch.
- Der Bildabstand richtet sich nach dem langsamsten offenen Geraet. Laeuft die
  Trust-Tastatur mit, sind es deren 70 ms; ist nur die Maus ausgewaehlt, 33 ms.

## Welche Geraete angesteuert werden

Seit 29.11.2026. Frueher entschied allein die Erkennung, welche Geraete die
Anwendung bedient. Das setzte voraus, dass jeder erkannte Treffer auch gewollt
ist. Jetzt kehrt sich das um.

- **Katalog** (`crates/urb-core/src/catalog.rs`): jede Treiberfabrik meldet
  ueber `DriverFactory::models` die Modelle, die sie bedient. Ein Eintrag
  beschreibt ein Modell, kein angestecktes Geraet, und hat einen stabilen
  Schluessel wie `razer:1532:006c`, der in den Einstellungen landet.
- Ein Modell kann mehrere USB-Kennungen tragen. Die Sharkoon-Maus meldet sich
  ueber Kabel und ueber ihren Empfaenger verschieden und ist trotzdem ein
  Geraet. Die Speicherriegel haben gar keine und stehen unter `ene-dram`.
- **Auswahl** (`ModelSelection`): `selected_models` in den Einstellungen.
  Ohne Eintrag hat noch niemand gewaehlt, dann gilt wie frueher alles, was
  gefunden wird, und die Oberflaeche bittet einmal darum. Eine leere Liste
  heisst dagegen ausdruecklich: keines.
- Was nicht ausgewaehlt ist, wird **nicht einmal geoeffnet**. Das ist nicht
  nur Anzeigesache: ein geoeffnetes Geraet bekommt beim Beenden einen
  Abschlusszustand geschrieben, und das soll nur Geraeten widerfahren, die der
  Nutzer urblightning anvertraut hat.
- Eine geaenderte Auswahl wirkt sofort. `EngineCommand::Reprobe` gibt die
  bisherigen Geraete frei, sucht neu und setzt das Arbeitsprofil darauf um.
  Der Aufruf wartet, bis das durch ist, sonst laese die Oberflaeche gleich
  danach noch die alte Liste. Scheitert die Suche, bleibt es bei den
  bisherigen Geraeten.
- In der Oberflaeche: `ui/src/components/device-picker.js`, erreichbar unter
  der Geraeteliste und in den Einstellungen.

## Start, Einstellungen und Autostart

Seit 15.10.2026. Einstellungen hinter dem Zahnrad in der Kopfzeile
(`ui/src/components/settings-panel.js`).

- **Zuletzt verwendeter Zustand:** jede Aenderung am Arbeitsprofil wird in
  `last-state.json` abgelegt, nicht im Ordner der Profile, sonst erschiene er
  in deren Auswahl. Beim Start gilt das Startprofil (`startup_profile`), sonst
  dieser Zustand.
- `startup_profile` ist getrennt von `active_profile`. Das zweite merkt sich
  nur, was in der Kopfzeile gewaehlt ist, und legte frueher nebenbei fest,
  womit die Anwendung startet.
- **Autostart:** XDG-Eintrag `~/.config/autostart/urblightning.desktop`
  (`crates/urb-config/src/autostart.rs`). Kein systemd-Dienst, wegen Linger
  startet die Nutzerinstanz mit dem Booten und nicht mit der Anmeldung. Ob er
  an ist, ergibt sich aus der Datei. `Exec` zeigt auf die installierte Kopie,
  der Pfad steht in Anfuehrungszeichen.
- **Start im Hintergrund:** Aufrufschalter `--hidden`. Das Fenster ist in
  `tauri.conf.json` unsichtbar angelegt und wird sonst im Setup gezeigt.
- **Alles aus/an:** „Alles aus“ setzt den Sammeleffekt auf Aus und merkt sich
  den vorherigen (`AppState::toggle_blackout`). Der zweite Klick holt ihn
  zurueck, die Effekte der Zonen bleiben dabei ohnehin im Profil. Nach einem
  Neustart ist der vorherige Sammeleffekt vergessen, dann gelten die Zonen.
- **Aktualisierung** (`src-tauri/src/update.rs`, seit 16.10.2026): die
  Anwendung kennt ueber `CARGO_MANIFEST_DIR` den Ordner, aus dem sie gebaut
  wurde, holt dort mit git den gewaehlten Branch (`update_branch`, ohne Wahl
  der ausgecheckte), baut wie in `CLAUDE.md` beschrieben, installiert und
  startet neu. Nur `--ff-only`. Ungesicherte Aenderungen oder ungepushte
  Commits blockieren. Gesucht wird eine Minute nach dem Start und alle sechs
  Stunden (`check_for_updates`), installiert nur auf Klick. Ausgabe der
  Werkzeuge in `update.log` im Ordner der Einstellungen. Der Neustart wartet in
  einer kleinen Shell, bis der alte Prozess weg ist, sonst beendete die
  Einzelinstanz-Pruefung den neuen.
- **Nur eine Instanz** ueber `tauri-plugin-single-instance`. Geraete und
  Effektmaschine fahren erst im Setup hoch, also nach dieser Pruefung. Vorher
  hatte ein zweiter Start alle Geraete geoeffnet und das Startprofil
  geschrieben, bevor er sich beendete.

## Oberflaeche

Die Gestaltung stammt aus dem Baukasten `urbdesign-basic`, Branch
`feature/design-ueberarbeitung`, Theme "Aero Plasma", uebernommen am 10.09.2026
vom Commit `f2fbf4dc`.

- `ui/src/styles/urbdesign/` enthaelt `tokens.css` und `components.css`
  **unveraendert**, damit ein spaeterer Abgleich moeglich bleibt.
- `ui/src/assets/urbdesign-icons.svg` ist der Symbolsatz, ebenfalls unveraendert.
- Der Satz kennt kein Sinnbild fuer Tastatur und Maus. Beide liegen als
  Ergaenzung in `ui/src/assets/urblightning-icons.svg`, statt die Fremddatei
  anzufassen.
- Anwendungseigene Stile stehen daneben in der Ebene `app` und halten die Regel
  des Baukastens ein: keine Rohfarben, keine Primitive mit dem Praefix `urb`,
  kein `background` in der Kurzform, keine Stilangaben im Markup.
- Nachpruefbar mit `python3 tools/pruefen-oberflaeche.py`. Das Skript prueft
  zusaetzlich, ob jedes verwendete Token und jedes verwendete Symbol existiert.

Einzige begruendete Abweichung: die Farbfelder der Firmware-Palette bekommen
ihren Farbwert ueber die Variable `--swatch-color` aus dem Skript, weil die
Palette vom Geraet kommt und nicht im Voraus als Stilregel formulierbar ist. Die
gesamte Gestaltung steht trotzdem im Stylesheet, uebergeben wird nur der Wert.

Die freie Farbauswahl ist ein eigener Baustein
(`ui/src/components/color-picker.js`): Farbring, Feld fuer Saettigung und
Hellwert, feste Farben, Eingabe als RGB und Hex. Ring und Feld werden auf eine
Leinwand gezeichnet, weil Farbverlaeufe sich nicht ohne Rohfarben als
Stilregel schreiben lassen. Das Farbfeld des Browsers oeffnete unter
WebKitGTK den Dialog von GTK mit fester Palette.

Die Oberflaeche baut den Editor nach jeder Meldung neu auf. Regler und
Farbauswahl melden deshalb erst beim Loslassen und zeigen waehrend des Ziehens
nur lokal an. Mit einer Meldung je Zwischenschritt riss das Ziehen nach dem
ersten Prozent ab.

## Stolpersteine, die Zeit gekostet haben

Hier festgehalten, damit sie kein zweites Mal Zeit kosten.

- **`custom-protocol` ist Pflicht.** Ohne das Merkmal in `src-tauri/Cargo.toml`
  bettet Tauri die Oberflaeche nicht ein, sondern sucht sie beim
  Entwicklungsserver. Der Release startet dann mit leerem Fenster und der
  Meldung, die Verbindung sei abgelehnt worden.
- **Der Entwicklungsserver laeuft auf Port 5183**, nicht auf dem Vite-Standard
  5173. Der ist auf diesem Rechner von einem anderen Projekt belegt, und die
  Anwendung laedt dann wortlos dessen Oberflaeche.
- **hidapi fuehrt einen Geraeteknoten mehrfach auf**, einmal je HID-Sammlung.
  Ohne Aussortieren erscheint die Tastatur sechsfach.
- **Die Anwendung startet nicht zwangslaeufig auf dem Hauptbildschirm.** Bei
  drei Bildschirmen hilft `wmctrl -i -r <id> -e 0,x,y,b,h`.
- **Ein Desktop-Eintrag braucht einen absoluten Pfad in `Exec`.** Die
  Arbeitsumgebung startet Eintraege mit dem Suchpfad der Anmeldesitzung, und
  darin fehlt `~/.local/bin`. Ein Eintrag mit blossem Programmnamen tut beim
  Anklicken schlicht nichts. `install.sh` setzt den Pfad deshalb selbst ein.
- **`kwriteconfig6` schreibt die Datei neu** und wirft dabei Kommentare weg und
  sortiert die Schluessel um. Der Schluessel zum Vertrauen steht deshalb direkt
  in der Vorlage.
- **`pkill -f urblightning` bringt die eigene Shell um**, weil das Muster auch
  auf die eigene Befehlszeile passt. `pkill -x urblightning` verwenden.
- **Tauri bettet eine neu gebaute Oberflaeche nicht immer ein.** Nach
  `npm --prefix ui run build` uebernimmt `cargo build` die neuen Dateien nur,
  wenn die Kiste `src-tauri` selbst neu uebersetzt wird. Sicher geht es mit
  `touch src-tauri/src/lib.rs src-tauri/build.rs` vor dem Bauen.
- **NVIDIA und WebKitGTK:** `Failed to create GBM buffer`, das Fenster kann
  leer bleiben. Abhilfe `WEBKIT_DISABLE_DMABUF_RENDERER=1`, setzt
  `src-tauri/src/main.rs` inzwischen selbst, wenn der Treiber geladen ist.
- **Erfolgsmeldungen erschienen nie.** `guard` in `ui/src/state/store.js`
  leerte die Hinweiszeile nach jeder erfolgreichen Aktion, also auch die
  Meldung, die die Aktion gerade gesetzt hatte. Jetzt wird vorher geleert.
- **Tauri raeumt beim Beenden den verwalteten Zustand nicht ab.** `app.exit`
  beendet den Prozess, ohne `Drop` der Effektmaschine zu durchlaufen, und
  Abmelden oder Herunterfahren schicken ein Signal, das niemand behandelte.
  Die Geraete wurden also nie freigegeben. Jetzt faehrt `RunEvent::Exit` die
  Maschine ausdruecklich herunter, und SIGTERM, SIGINT und SIGHUP fuehren
  ueber `signal-hook` in dasselbe geordnete Beenden.
- **Auch `pkill -f sharkoon-watch` bringt die eigene Shell um**, aus demselben
  Grund wie bei urblightning. Werkzeuge mit `pkill -x` beenden.
- **Der Menueeintrag startet eine Kopie**, nicht das Programm im Projekt. Nach
  jedem Neubauen muss `packaging/desktop/install.sh` erneut laufen, sonst
  startet die Verknuepfung stillschweigend einen alten Stand. Pruefen mit
  `cmp ~/.local/bin/urblightning target/release/urblightning`.
- **Fensterknoepfe unter Wayland mit NVIDIA.** GTK zeichnet die Leiste dort
  selbst, und im Fenstermodus kamen keine Klicks an. Schliessen ging erst nach
  dem Maximieren. `main.rs` setzt deshalb unter NVIDIA `GDK_BACKEND=x11`, wenn
  XWayland laeuft. Modrinth braucht auf demselben Rechner aus demselben Grund
  X11.
- **Leerer gruener Rahmen nach Erfolgsmeldungen.** `.alert` setzt
  `display: flex` und hebt damit `hidden` auf. Die Hinweiszeile muss beim
  Ausblenden auch ihre Klasse verlieren.
- **Ein noch scharfer Direktmodus beim Start.** Wurde das Board nicht
  freigegeben, enthaelt der gelesene Zustand die Hoechstlaengen 200 und 240.
  Als Vorlage uebernommen, zeigte die Oberflaeche 240 LEDs, und Effekte kamen
  nicht mehr an. Der Zustand wird jetzt verworfen.
- **Streifenlaenge sprang zurueck.** Das Feld zeigte den Wert des Geraets,
  und das Neuladen der Oberflaeche lief der Effektmaschine voraus. Die Laenge
  steht jetzt im Profil, das Feld zeigt diesen Wert.
- **Luefter wurden dunkel, als die Grafikkarte umgestellt wurde.** JRAINBOW2
  war zu kurz eingestellt (49), im Direktmodus blieb der Rest des Streifens
  schwarz. Am Zielrechner braucht JRAINBOW2 71.
- **Zwei Programme am SMBus.** Beim Anmelden lief das OpenRGB-Profil
  gleichzeitig mit urblightning, eine Riegelkennung kam als `UDA0-E6K5-0101`
  an und der Riegel fehlte. Die Kennung wird jetzt mehrfach gelesen, und der
  OpenRGB-Autostart ist am Zielrechner abgeschaltet
  (`~/.config/OpenRGB/autostart-backup/openrgb-preset.desktop`).

## Was noch offen ist

Die groesseren Vorhaben stehen sortiert in `ROADMAP.md`.

1. **Tastenbelegung der Maus.** Sie wird mitgeschrieben, aber nicht angeboten:
   der Aufbau eines Eintrags ist bekannt, die Bedeutung der Werte nur teilweise.
   Bis dahin stehen dort die Werte des Herstellers.
2. **Zuordnung Leuchtstelle zu Taste.** Sie steht in der Herstellersoftware
   unter `backend/others/SKLocation.js`. Ohne sie wird das Raster der Tastatur
   als durchgehende Kette gefuehrt, was fuer laufende Effekte reicht, fuer eine
   Beleuchtung einzelner Tasten aber nicht.
3. **Bruecke zu OpenRGB** als Rueckfallweg fuer Geraete ohne eigenen Treiber.
   Vorgesehen in den Einstellungen unter `openrgb_bridge`, noch nicht
   umgesetzt. Die Speicherriegel brauchen sie nicht mehr, sie haben einen
   eigenen Treiber.
4. **Auslieferung.** AppImage und Debian-Paket sind in `tauri.conf.json`
   vorbereitet, aber noch nie gebaut worden. Es gibt bisher keine Ablaeufe fuer
   automatische Erstellung.
5. **PDF-Fassung der Doku.** `docs/build-pdf.sh` ist geschrieben, aber noch nie
   ausgefuehrt worden. Die PDFs unter `docs/protokolle/` sind von Hand ueber
   das Brave-Flatpak erzeugt, das das Skript nicht findet:
   `flatpak run com.brave.Browser --headless=new --disable-gpu
   --no-pdf-header-footer --print-to-pdf=<ziel>.pdf file://<quelle>.html`
6. **DPI-Stufen der Sharkoon-Maus.** Sie stehen lesbar im Speicher, ihre
   Kodierung passt aber nicht zur Formel der Compx-Referenz. Erst danach lassen
   sich DPI und Abfragerate anbieten.
7. **Ladestand der Sharkoon-Maus in der Oberflaeche.** Das Kommando ist
   bekannt und wird bereits verwendet.
8. **Gemerkte Farbe fuer Statisch und Atmen** ueberlebt keinen Neustart.
9. **Speicherriegel nach dem Einschalten.** Dass urblightning sie ohne OpenRGB
   selbst auf ihre Adressen verteilt, ist noch nicht nach einem Kaltstart
   beobachtet.
10. **Gerechnete Effekte auf den Riegeln** bremsen das Board, weil der SMBus
    langsam ist. Abhilfe waere ein eigener Faden fuer die Riegel.
11. **Gerechnete Effekte ueber die Zonen der Razer-Maus hinweg**, also einmal
    rund um die Maus. Dafuer braucht es die raeumliche Anordnung aus Punkt 7
    der Roadmap.

## Einrichtung auf einem frischen System

```bash
sudo packaging/udev/install.sh     # einmalig, sonst kein Geraetezugriff
npm --prefix ui install
cargo run -p urb-drivers --example probe    # zeigt, was gefunden wird

npm --prefix ui run build
cargo build --release -p urblightning       # Release, nicht Debug, siehe unten
./target/release/urblightning
```

Ein Debug-Build sucht die Oberflaeche beim Entwicklungsserver. Zum Entwickeln
mit selbsttaetigem Neuladen deshalb `npm --prefix ui run dev` in einer zweiten
Sitzung starten und dann `cargo run -p urblightning`.

Menueeintrag, Symbole und wahlweise eine Verknuepfung auf der Arbeitsflaeche:

```bash
packaging/desktop/install.sh --desktop
```

Schreibt nur unterhalb von `~/.local`, kopiert dabei auch das Programm nach
`~/.local/bin`. Der Aufruf lautet danach schlicht `urblightning`.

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
| Doku und Liesmich | Protokolle festgehalten, Projektstand angelegt |
| Hardwarepruefung | drei Fehler behoben, Tastatur schreibt blind |
| Design uebernommen | Baukasten urbdesign-basic, Oberflaeche neu aufgebaut |
| Menueeintrag | Verknuepfung auf der Arbeitsflaeche, absoluter Pfad noetig |
| Maus entschluesselt | Protokoll und Profilblock vollstaendig |
| Maus angesteuert | DPI-Stufen mitverwaltet, Aenderungen werden gesammelt |
| Umlaute | sichtbare Texte mit echten Umlauten, Bezeichner unveraendert |
| Sharkoon-Maus angesteuert | Compx-Protokoll, Zustand lesbar, Tastenrunde, geordnetes Beenden |
| NVIDIA-Abhilfe | DMA-BUF-Darstellung unter NVIDIA selbsttaetig abgeschaltet |
| Oberflaeche | Farbwaehler, Regler beim Loslassen, Effekte je Geraet |
| Gluehbirne | neues Zeichen der Anwendung statt des Blitzes |
| Doku Sharkoon | Protokollseite, Roadmap, Hinweise fuer die Arbeit am Repo |
| Autostart | Einstellungen, Start mit der Anmeldung, Startprofil, eine Instanz |
| Meldungen | Erfolgsmeldungen verschwinden, erledigte Fehler auch |
| Sharkoon-Tastatur | VIA auf QMK, eigene Effektlisten der Geraete als Kacheln |
| Mainboard B650 EDGE, RAM | Board-Profile, eigene Streifenpakete, ENE-Riegel als Zonen, Alles aus/an |
| RAM-Kennung | verstuemmelte Kennung beim gleichzeitigen Zugriff erneut lesen |
| Fensterleiste | unter NVIDIA ueber X11, leere Hinweisleiste behoben |
| Doku Mainboard und RAM | Protokollseiten, Projektstand, Roadmap, udev-Regel fuer den SMBus |
| Aktualisierung | aus dem Repository, Branch waehlbar, Bau und Neustart auf Klick |
| Geraeteauswahl | Katalog der bekannten Modelle, Auswahl statt blosser Erkennung |
| Razer Mamba Elite | erweiterte Matrix, vier Zonen, Firmware-Regenbogen und Direktmodus |
| Regenbogen stehend | unbewegter Farbkreis, je Zone einmal, als einziges Bild |
