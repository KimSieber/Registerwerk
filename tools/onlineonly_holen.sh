#!/bin/bash
# onlineonly_holen.sh - baut das Werkzeug onlineonly fuer das Programmpaket (v0.2.0)
#
# onlineonly (github.com/Zamua/onlineonly, MIT) stellt Dateien der klassischen
# Dropbox auf "nur online". Registerwerk ruft es nach dem Delta-Lauf auf. Es
# gibt keine fertigen Programmdateien, deshalb baut dieses Skript es aus dem
# Quelltext einer festen Version, wie Homebrew auch. Das Ergebnis kommt als
# Sidecar (bundle.externalBin in src-tauri/tauri.conf.json) ins Paket, neben
# das Programm, und wird mit ihm signiert und notarisiert.
#
#     bibliotheken/onlineonly/onlineonly-<Ziel>   das Werkzeug, Name mit dem
#                                                 Ziel von Rust (aarch64-apple-darwin),
#                                                 wie Tauri es fuer Sidecars verlangt
#     bibliotheken/onlineonly/LICENSE             Lizenz (MIT)
#     bibliotheken/onlineonly/VERSION             Version und Pruefsumme
#
# Version und SHA-256 des Quelltext-Archivs sind fest eingetragen. Die
# Pruefsumme stimmt mit der Homebrew-Formel zamua/tap/onlineonly ueberein.
# Ein Archiv mit anderer Pruefsumme wird nicht entpackt. Vor dem Ablegen
# laufen die Tests des Werkzeugs (ohne Dropbox, mit einem Ersatz).
#
# Voraussetzung: macOS mit den Xcode Command Line Tools (xcode-select --install).
#
# Aufruf im Projektordner, einmal je Geraet und nach jedem Wechsel der Version:
#     bash tools/onlineonly_holen.sh
#
# Das Skript ueberschreibt einen vorhandenen Stand und loescht sonst nichts.

set -euo pipefail
cd "$(dirname "$0")/.." || exit 1

VERSION="0.1.3"
SUMME="ffa46c89846a6782a8592f052f4468d4cd4d9d0ec106a7662b032327d37835cb"
URL="https://github.com/Zamua/onlineonly/archive/refs/tags/v${VERSION}.tar.gz"
ZIEL="bibliotheken/onlineonly"

if [ "$(uname -s)" != "Darwin" ]; then
    echo "onlineonly laeuft nur unter macOS."
    exit 1
fi
RUST_ZIEL="$(rustc -vV | sed -n 's/^host: //p')"
if [ -z "$RUST_ZIEL" ]; then
    echo "Ziel von Rust nicht erkannt (rustc -vV)."
    exit 1
fi

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

echo "Lade onlineonly ${VERSION} ..."
curl -fsSL -o "$TMP/onlineonly.tgz" "$URL"
IST="$(shasum -a 256 "$TMP/onlineonly.tgz" | cut -d' ' -f1)"
if [ "$IST" != "$SUMME" ]; then
    echo "Pruefsumme stimmt nicht. Erwartet ${SUMME}, erhalten ${IST}. Nichts geaendert."
    exit 1
fi
echo "Pruefsumme stimmt."
tar xzf "$TMP/onlineonly.tgz" -C "$TMP"
QUELLE="$TMP/onlineonly-${VERSION}"

echo "Baue und teste ..."
make -C "$QUELLE" onlineonly build/tests >/dev/null
"$QUELLE/build/tests"
GEBAUT="$("$QUELLE/onlineonly" --version)"
case "$GEBAUT" in
    *"$VERSION"*) ;;
    *) echo "Unerwartete Version: ${GEBAUT}. Nichts geaendert."; exit 1 ;;
esac

mkdir -p "$ZIEL"
# Ersetzen statt ueberschreiben, wie bei PDFium: macOS beendet sonst einen
# Prozess, der eine an Ort und Stelle ueberschriebene Programmdatei startet.
cp "$QUELLE/onlineonly" "$ZIEL/onlineonly-${RUST_ZIEL}.neu"
mv -f "$ZIEL/onlineonly-${RUST_ZIEL}.neu" "$ZIEL/onlineonly-${RUST_ZIEL}"
cp "$QUELLE/LICENSE" "$ZIEL/LICENSE"
printf 'onlineonly %s\nsha256 %s\n' "$VERSION" "$SUMME" > "$ZIEL/VERSION"

echo
echo "Abgelegt in $ZIEL:"
ls -l "$ZIEL"
