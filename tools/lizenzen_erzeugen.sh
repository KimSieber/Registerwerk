#!/bin/bash
# lizenzen_erzeugen.sh - erzeugt lizenzen/drittanbieter.html (v0.1.9)
#
# Die Seite sammelt Copyright-Vermerke und Lizenztexte aller Bibliotheken, die
# im Programm stecken. Die Lizenzen (MIT, BSD, Apache ...) verlangen, dass
# sie dem Programm beiliegen. Registerwerk öffnet sie aus dem Dialog
# „Über Registerwerk“ (Ressource lizenzen/drittanbieter.html, siehe
# bundle.resources in src-tauri/tauri.conf.json).
#
# Die Seite ist versioniert, damit ein frischer Klon ohne cargo-about baut.
# Neu erzeugen nach jeder Änderung an Cargo.lock oder package-lock.json und
# nach neuem PDFium, Tesseract oder onlineonly.
#
# Voraussetzungen, einmal je Gerät:
#     cargo install cargo-about --version 0.9.3 --locked --features cli
#     bash tools/pdfium_holen.sh
#     bash tools/tesseract_holen.sh
#     bash tools/onlineonly_holen.sh
#     npm ci
#
# Aufruf im Projektordner:
#     bash tools/lizenzen_erzeugen.sh
#
# Erlaubte Lizenzen stehen in lizenzen/about.toml. Bringt eine neue
# Abhängigkeit eine andere mit, bricht cargo about ab: Die Lizenz ist dann
# bewusst zu prüfen und erst danach dort einzutragen.

set -euo pipefail
cd "$(dirname "$0")/.." || exit 1

ARBEIT="target/lizenzen"
mkdir -p "$ARBEIT"

for d in bibliotheken/pdfium/licenses bibliotheken/tesseract bibliotheken/onlineonly/LICENSE node_modules; do
    if [ ! -e "$d" ]; then
        echo "Fehlt: $d (siehe Voraussetzungen oben in diesem Skript)" >&2
        exit 1
    fi
done

echo "Rust-Bibliotheken (cargo about) ..."
cargo about generate --locked --format json -c lizenzen/about.toml -o "$ARBEIT/rust.json"

# Ordner von sqlcipher-src: steckt im Programm, fehlt aber bei cargo about
# (nur Bau-Abhängigkeit von libsqlite3-sys, siehe scripts/lizenzen.mjs)
SQLCIPHER="$(cargo metadata --locked --format-version 1 --filter-platform aarch64-apple-darwin \
    | node -e 'let s="";process.stdin.on("data",d=>s+=d).on("end",()=>{const p=JSON.parse(s).packages.find(p=>p.name==="sqlcipher-src");if(!p)process.exit(1);console.log(require("path").dirname(p.manifest_path))})')"

node scripts/lizenzen.mjs "$ARBEIT/rust.json" lizenzen/drittanbieter.html "$SQLCIPHER"
