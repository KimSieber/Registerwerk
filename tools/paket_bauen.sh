#!/bin/bash
# paket_bauen.sh - baut, signiert und notarisiert das Programmpaket fuer macOS (v0.2.0)
#
# Ergebnis in target/paket/:
#     Registerwerk_<Version>_aarch64.dmg          signiert, notarisiert, Ticket angeheftet
#     Registerwerk_<Version>_aarch64.dmg.sha256   Pruefsumme fuer das Release auf GitHub
#
# Ablauf:
#   1. Tauri baut die App (nur .app, ohne eigene Signatur)
#   2. Signieren von innen nach aussen mit der Identitaet "Developer ID
#      Application", Hardened Runtime und Zeitstempel: zuerst jede Mach-O-Datei
#      im Paket (PDFium, Sidecar onlineonly), dann die App selbst
#   3. DMG mit Verweis auf /Programme, signiert
#   4. Notarisierung bei Apple (xcrun notarytool, wartet auf das Ergebnis),
#      Ticket an die DMG heften (stapler)
#   5. Pruefung wie auf einem fremden Mac (spctl, stapler validate)
#
# Keine Zugangsdaten im Repo:
#   - Die Identitaet sucht das Skript im Schluesselbund. Es muss genau eine
#     "Developer ID Application" geben, sonst REGISTERWERK_IDENTITAET setzen.
#   - Die Notarisierung nutzt ein Profil von notarytool im Schluesselbund,
#     angelegt mit `xcrun notarytool store-credentials` (API-Schluessel von
#     App Store Connect). Name: sieber-bw-notar, sonst REGISTERWERK_NOTAR_PROFIL.
#     Beide Variablen gelten nur fuer dieses Skript, nie fuer das Programm.
#
# Berechtigungen (Entitlements): keine. Registerwerk laeuft ohne Sandbox,
# PDFium wird mit derselben Identitaet signiert und darf deshalb unter der
# Hardened Runtime geladen werden. Tesseract ist eingebaut.
#
# Voraussetzungen: macOS auf Apple Silicon, Xcode Command Line Tools, die
# Skripte pdfium_holen.sh, tesseract_holen.sh und onlineonly_holen.sh einmal
# ausgefuehrt, npm ci.
#
# Aufruf im Projektordner:
#     bash tools/paket_bauen.sh              bauen, signieren, notarisieren
#     bash tools/paket_bauen.sh --ohne-notar bauen und signieren (Probe, ohne Apple)
#
# Das Skript loescht und schreibt nur in target/paket/.

set -euo pipefail
cd "$(dirname "$0")/.." || exit 1

NOTAR=1
if [ "${1:-}" = "--ohne-notar" ]; then NOTAR=0; fi

fehler() { echo "FEHLER: $*" >&2; exit 1; }
schritt() { echo; echo "== $* =="; }

[ "$(uname -s)" = "Darwin" ] || fehler "Das Paket fuer macOS entsteht nur unter macOS."
[ "$(uname -m)" = "arm64" ] || fehler "Gebaut wird nur fuer Apple Silicon (arm64)."
diskutil image create from --help >/dev/null 2>&1 || fehler "diskutil image fehlt (macOS zu alt fuer den Bau des Pakets)."

VERSION="$(node -p "require('./src-tauri/tauri.conf.json').version")"
NAME="Registerwerk_${VERSION}_aarch64"
AUS="target/paket"
APP_GEBAUT="target/cargo/release/bundle/macos/Registerwerk.app"
PROFIL="${REGISTERWERK_NOTAR_PROFIL:-sieber-bw-notar}"

schritt "Voraussetzungen"
for d in bibliotheken/pdfium/lib bibliotheken/tesseract/tessdata/standard bibliotheken/onlineonly/LICENSE node_modules; do
    [ -e "$d" ] || fehler "Fehlt: $d (siehe Voraussetzungen oben in diesem Skript)"
done
[ -x "bibliotheken/onlineonly/onlineonly-aarch64-apple-darwin" ] || fehler "Fehlt: onlineonly (bash tools/onlineonly_holen.sh)"

if [ -n "${REGISTERWERK_IDENTITAET:-}" ]; then
    IDENTITAET="$REGISTERWERK_IDENTITAET"
else
    IDENTITAETEN="$(security find-identity -v -p codesigning | sed -n 's/.*"\(Developer ID Application: .*\)"$/\1/p')"
    ANZAHL="$(printf '%s' "$IDENTITAETEN" | grep -c . || true)"
    [ "$ANZAHL" = "1" ] || fehler "Erwartet genau eine Identitaet \"Developer ID Application\", gefunden: ${ANZAHL}. REGISTERWERK_IDENTITAET setzen."
    IDENTITAET="$IDENTITAETEN"
fi
echo "Version:     ${VERSION}"
echo "Identitaet:  ${IDENTITAET}"
if [ "$NOTAR" = "1" ]; then
    echo "Notar-Profil: ${PROFIL}"
else
    echo "Notarisierung: aus (--ohne-notar)"
fi
if [ -n "$(GIT_OPTIONAL_LOCKS=0 git status --porcelain 2>/dev/null)" ]; then
    echo "Hinweis: Der Stand hat nicht committete Aenderungen. Fuer ein Release erst committen."
fi

schritt "1. App bauen"
npm run tauri build -- --bundles app
[ -d "$APP_GEBAUT" ] || fehler "App nicht gefunden: $APP_GEBAUT"

rm -rf "$AUS"
mkdir -p "$AUS/dmg"
APP="$AUS/dmg/Registerwerk.app"
cp -R "$APP_GEBAUT" "$APP"

schritt "2. Signieren"
signieren() {
    codesign --force --timestamp --options runtime --sign "$IDENTITAET" "$1"
}
HAUPT="$APP/Contents/MacOS/registerwerk"
[ -f "$HAUPT" ] || fehler "Hauptprogramm nicht gefunden: $HAUPT"
# Von innen nach aussen: jede Mach-O-Datei ausser dem Hauptprogramm
while IFS= read -r -d '' f; do
    if [ "$f" != "$HAUPT" ] && file -b "$f" | grep -q 'Mach-O'; then
        echo "  ${f#"$APP"/}"
        signieren "$f"
    fi
done < <(find "$APP/Contents" -type f -print0)
echo "  Registerwerk.app"
signieren "$APP"
codesign --verify --deep --strict --verbose=2 "$APP"

schritt "3. DMG"
ln -s /Applications "$AUS/dmg/Programme"
DMG="$AUS/${NAME}.dmg"
# diskutil image statt hdiutil create (dort als veraltet gemeldet). ULFO:
# komprimiert mit LZFSE, lesbar ab macOS 10.11
diskutil image create from --format ULFO --volumeName "Registerwerk ${VERSION}" "$AUS/dmg" "$DMG" >/dev/null
codesign --force --timestamp --sign "$IDENTITAET" "$DMG"
rm -rf "$AUS/dmg"

if [ "$NOTAR" = "1" ]; then
    schritt "4. Notarisieren (dauert meist wenige Minuten)"
    if ! xcrun notarytool submit "$DMG" --keychain-profile "$PROFIL" --wait | tee "$AUS/notarisierung.txt"; then
        fehler "notarytool ist fehlgeschlagen, siehe $AUS/notarisierung.txt"
    fi
    grep -q 'status: Accepted' "$AUS/notarisierung.txt" || {
        ID="$(sed -n 's/^ *id: //p' "$AUS/notarisierung.txt" | head -1)"
        fehler "Apple hat das Paket nicht angenommen. Protokoll: xcrun notarytool log ${ID} --keychain-profile ${PROFIL}"
    }
    xcrun stapler staple "$DMG"

    schritt "5. Pruefen wie auf einem fremden Mac"
    xcrun stapler validate "$DMG"
    spctl --assess --type open --context context:primary-signature --verbose=2 "$DMG"
fi

shasum -a 256 "$DMG" | sed "s|$AUS/||" > "$DMG.sha256"

schritt "Fertig"
ls -l "$AUS"
cat "$DMG.sha256"
