#!/usr/bin/env bash
#
# Installiert die udev-Regeln, damit urblightning ohne Systemverwalterrechte
# auf die Beleuchtung zugreifen kann. Einmal ausfuehren, danach nie wieder.

set -euo pipefail

RULES_FILE="60-urblightning.rules"
TARGET_DIR="/etc/udev/rules.d"
SOURCE_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

if [[ $EUID -ne 0 ]]; then
    echo "Bitte mit sudo ausfuehren: sudo $0" >&2
    exit 1
fi

if [[ ! -f "${SOURCE_DIR}/${RULES_FILE}" ]]; then
    echo "Regeldatei ${SOURCE_DIR}/${RULES_FILE} nicht gefunden" >&2
    exit 1
fi

install -m 0644 "${SOURCE_DIR}/${RULES_FILE}" "${TARGET_DIR}/${RULES_FILE}"
echo "Regeln nach ${TARGET_DIR}/${RULES_FILE} kopiert"

udevadm control --reload-rules
udevadm trigger --subsystem-match=hidraw
udevadm trigger --subsystem-match=usb
udevadm trigger --subsystem-match=i2c-dev
echo "udev neu geladen"

echo
echo "Fertig. Falls die Geraete weiterhin nicht erreichbar sind, einmal"
echo "abmelden und wieder anmelden oder die Geraete neu einstecken."
