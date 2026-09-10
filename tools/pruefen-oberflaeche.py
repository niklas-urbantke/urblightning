#!/usr/bin/env python3
"""Prueft die Oberflaeche gegen die Regeln des Baukastens urbDesign.

Der Baukasten bringt ein eigenes, umfangreicheres Skript mit. Es setzt seine
eigene Verzeichnisstruktur voraus und laesst sich hier nicht anwenden. Dieses
Skript prueft stattdessen genau die Regeln, die fuer den anwendungseigenen
Anteil gelten, und zusaetzlich, dass jedes verwendete Token tatsaechlich
existiert.

Aufruf aus dem Wurzelverzeichnis des Projekts:

    python3 tools/pruefen-oberflaeche.py

Rueckgabewert 1 bei Verstoessen, damit es sich in einen Hook haengen laesst.
"""

import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
STYLES = ROOT / "ui" / "src" / "styles"
COMPONENTS = ROOT / "ui" / "src"

# Der uebernommene Baukasten. Er darf Rohwerte enthalten, das ist seine Aufgabe.
VENDORED = STYLES / "urbdesign"

fehler = []
geprueft = 0


def eigene_stylesheets():
    """Alle Stildateien, die zur Anwendung gehoeren, ohne den Baukasten."""
    return [p for p in STYLES.rglob("*.css") if VENDORED not in p.parents]


def eigene_skripte():
    return list(COMPONENTS.rglob("*.js"))


def melde(datei, zeile, text):
    fehler.append(f"{datei.relative_to(ROOT)}:{zeile}: {text}")


# Regel 1: keine Rohfarben, keine Primitive

ROHFARBE = re.compile(r"#[0-9a-fA-F]{3,8}\b|\brgba?\(|\bhsla?\(")
PRIMITIV = re.compile(r"--urb-[a-z]")

for datei in eigene_stylesheets():
    geprueft += 1
    for nummer, zeile in enumerate(datei.read_text(encoding="utf-8").splitlines(), 1):
        # Kommentare duerfen Farbwerte nennen, etwa um eine Entscheidung zu erklaeren
        ohne_kommentar = re.sub(r"/\*.*?\*/", "", zeile)
        if ROHFARBE.search(ohne_kommentar):
            melde(datei, nummer, "Rohfarbe statt Token")
        if PRIMITIV.search(ohne_kommentar):
            melde(datei, nummer, "Primitiv urb statt semantisches Token")


# Regel 2: kein background in der Kurzform
#
# Die Kurzform setzt background-origin zurueck. Das System stellt es auf
# border-box, weil ein Verlauf sonst nur ueber die innere Flaeche aufgespannt
# und im Bereich des Rahmens mit seiner Endfarbe fortgesetzt wird. Sichtbar
# wird das als andersfarbiger Saum.

KURZFORM = re.compile(r"(?<![-\w])background\s*:")

for datei in eigene_stylesheets():
    for nummer, zeile in enumerate(datei.read_text(encoding="utf-8").splitlines(), 1):
        if KURZFORM.search(re.sub(r"/\*.*?\*/", "", zeile)):
            melde(datei, nummer, "background in der Kurzform, background-color oder -image verwenden")


# Regel 3: keine Stilangaben im Markup

STYLE_ATTRIBUT = re.compile(r"""["']style["']\s*[:,]|\.style\.(?!setProperty)""")

for datei in eigene_skripte():
    geprueft += 1
    for nummer, zeile in enumerate(datei.read_text(encoding="utf-8").splitlines(), 1):
        if STYLE_ATTRIBUT.search(zeile):
            melde(datei, nummer, "Stilangabe im Markup, gehoert in ein Stylesheet")


# Regel 4: jedes verwendete Token muss es geben

tokens_text = (VENDORED / "tokens.css").read_text(encoding="utf-8")
bekannte = set(re.findall(r"(--[a-z0-9-]+)\s*:", tokens_text))
# Was die Anwendung selbst definiert, zaehlt ebenfalls als bekannt
for datei in eigene_stylesheets():
    bekannte.update(re.findall(r"(--[a-z0-9-]+)\s*:", datei.read_text(encoding="utf-8")))

for datei in eigene_stylesheets():
    for nummer, zeile in enumerate(datei.read_text(encoding="utf-8").splitlines(), 1):
        for token in re.findall(r"var\((--[a-z0-9-]+)", zeile):
            if token not in bekannte:
                melde(datei, nummer, f"unbekanntes Token {token}")


# Regel 5: jedes verwendete Symbol muss im Sprite liegen

sprites = ""
for name in ("urbdesign-icons.svg", "urblightning-icons.svg"):
    pfad = ROOT / "ui" / "src" / "assets" / name
    if pfad.exists():
        sprites += pfad.read_text(encoding="utf-8")

vorhandene = set(re.findall(r'id="([a-z0-9-]+)"', sprites))

for datei in eigene_skripte():
    inhalt = datei.read_text(encoding="utf-8")
    # Nur die Aufrufe des Symbolhelfers, keine beliebigen Zeichenketten
    for name in re.findall(r'\bicon\(\s*"([a-z0-9-]+)"', inhalt):
        if name not in vorhandene:
            fehler.append(f"{datei.relative_to(ROOT)}: Symbol {name} fehlt im Sprite")

# Symbole aus Tabellen erfasst der Ausdruck oben nicht, deshalb zusaetzlich
# alle Werte, die wie eine Symbolkennung aussehen und einem symbol-Schluessel folgen
for datei in eigene_skripte():
    inhalt = datei.read_text(encoding="utf-8")
    for name in re.findall(r'symbol:\s*"([a-z0-9-]+)"', inhalt):
        if name not in vorhandene:
            fehler.append(f"{datei.relative_to(ROOT)}: Symbol {name} fehlt im Sprite")


if fehler:
    print(f"{len(fehler)} Verstoss(e) gefunden:\n")
    for eintrag in fehler:
        print(f"  {eintrag}")
    sys.exit(1)

print(f"{geprueft} Dateien geprueft, keine Verstoesse.")
