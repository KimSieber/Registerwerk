// Lizenzhinweise der Fremdbibliotheken (v0.1.9) als eine HTML-Seite,
// erzeugt von tools/lizenzen_erzeugen.sh.
//
// Drei Quellen:
//   1. Rust-Crates: Ausgabe von `cargo about generate --format json`,
//      gleiche Lizenztexte schon zusammengefasst
//   2. npm-Pakete, die im Programm landen (ohne devDependencies)
//   3. Bibliotheken, Werkzeuge und Schriften außerhalb von Cargo und npm:
//      PDFium, Tesseract, Leptonica, Sprachdaten, onlineonly, DejaVu Sans Mono
//   4. SQLCipher: steckt im Programm, ist bei libsqlite3-sys aber nur als
//      Bau-Abhängigkeit (sqlcipher-src) eingetragen und fehlt deshalb bei
//      cargo about. Den Ordner der Crate sucht tools/lizenzen_erzeugen.sh.
//
// Die Seite enthält keine Pfade dieses Geräts (cargo about liefert sie mit,
// sie werden nicht übernommen).
//
// Aufruf: node scripts/lizenzen.mjs <rust.json> <ziel.html> <Ordner von sqlcipher-src>

import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

/** Maskiert Text für HTML. */
export function maskieren(text) {
  return String(text)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

/**
 * Gruppen aus der Ausgabe von cargo about: je Lizenztext die Crates, die ihn
 * verwenden. Eigene Crates fehlen dort schon (`private.ignore`).
 */
export function rustGruppen(about) {
  return about.licenses.map((l) => ({
    lizenz: l.id,
    name: l.name,
    pakete: [...new Set(l.used_by.map((u) => `${u.crate.name} ${u.crate.version}`))].sort(),
    text: l.text,
  }));
}

/** Pakete aus package-lock.json, die ins Programm kommen (ohne dev). */
export function npmPakete(lock) {
  return Object.entries(lock.packages)
    .filter(([pfad, p]) => pfad.startsWith("node_modules/") && !p.dev)
    .map(([pfad, p]) => ({ pfad, name: pfad.slice(pfad.lastIndexOf("node_modules/") + 13), version: p.version, lizenz: p.license }))
    .sort((a, b) => a.name.localeCompare(b.name));
}

/** Namen von Lizenzdateien, etwa LICENSE, LICENSE.md oder LICENSE-MIT und LICENSE-APACHE-2.0. */
export const LIZENZDATEI = /^(licen[cs]e|copying)([-_.][\w.-]+)?$/i;

/** Text der Lizenzdateien eines Pakets im Ordner `ordner`, oder `null`. */
export function lizenzdatei(ordner) {
  if (!existsSync(ordner)) return null;
  const dateien = readdirSync(ordner).filter((n) => LIZENZDATEI.test(n)).sort();
  if (dateien.length === 0) return null;
  const texte = dateien.map((n) => readFileSync(join(ordner, n), "utf8").trim());
  return dateien.length === 1 ? texte[0] : dateien.map((n, i) => `${n}\n\n${texte[i]}`).join("\n\n\n");
}

/** Fasst Einträge mit gleichem Text zu Gruppen zusammen, in der Reihenfolge des ersten Auftretens. */
export function zusammenfassen(eintraege) {
  const gruppen = new Map();
  for (const e of eintraege) {
    const schluessel = `${e.lizenz}\n${e.text.trim()}`;
    const g = gruppen.get(schluessel);
    if (g) g.pakete.push(...e.pakete);
    else gruppen.set(schluessel, { ...e, pakete: [...e.pakete] });
  }
  return [...gruppen.values()];
}

function gruppeHtml(g) {
  return `<section>
<h3>${maskieren(g.name ?? g.lizenz)}</h3>
<p class="pakete">${g.pakete.map(maskieren).join(", ")}</p>
<pre>${maskieren(g.text.trim())}</pre>
</section>`;
}

/** Baut die ganze Seite. `teile`: Liste von { titel, einleitung, gruppen }. */
export function seiteBauen(version, teile) {
  const inhalt = teile
    .map(
      (t) => `<h2>${maskieren(t.titel)}</h2>
<p>${maskieren(t.einleitung)}</p>
${t.gruppen.map(gruppeHtml).join("\n")}`,
    )
    .join("\n");
  return `<!DOCTYPE html>
<html lang="de">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Registerwerk – Lizenzen der Bibliotheken</title>
<style>
:root { color-scheme: light dark; --leise: #5d6b85; --grund: #f3f5f9; }
@media (prefers-color-scheme: dark) { :root { --leise: #9aa8c4; --grund: #1a2438; } }
body { max-width: 880px; margin: 0 auto; padding: 32px 24px 64px; font: 15px/1.55 -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif; }
h1 { font-size: 26px; margin-bottom: 4px; }
h2 { margin-top: 40px; padding-top: 16px; border-top: 1px solid #8fa3c8; }
h3 { margin: 24px 0 2px; font-size: 15px; }
.pakete, .leise { color: var(--leise); font-size: 13px; }
pre { padding: 12px 14px; border-radius: 8px; background: var(--grund); white-space: pre-wrap; font-size: 12px; line-height: 1.45; max-height: 360px; overflow: auto; }
</style>
</head>
<body>
<h1>Lizenzen der Bibliotheken</h1>
<p class="leise">Registerwerk ${maskieren(version)} · © Kim Sieber · MIT-Lizenz</p>
<p>Registerwerk enthält Bibliotheken anderer Projekte. Ihre Urheber stellen sie unter den folgenden Lizenzen zur Verfügung. Diese Seite gibt die Copyright-Vermerke und Lizenztexte wieder, wie die Lizenzen es verlangen.</p>
${inhalt}
</body>
</html>
`;
}

/** Bibliotheken außerhalb von Cargo und npm, mit ihrer Lizenz im Projektordner. */
function weitere(projekt, sqlcipher) {
  const lesen = (pfad) => readFileSync(join(projekt, pfad), "utf8");
  const pdfium = join(projekt, "bibliotheken/pdfium/licenses");
  const eintraege = [
    { lizenz: "BSD-3-Clause", name: "PDFium", pakete: ["PDFium (pdfium-binaries)"], text: lesen("bibliotheken/pdfium/LICENSE") },
    ...readdirSync(pdfium)
      .sort()
      .map((n) => ({
        lizenz: n,
        name: `In PDFium enthalten: ${n.replace(/\.(txt|md|ijg)$/, "")}`,
        pakete: ["PDFium"],
        text: readFileSync(join(pdfium, n), "utf8"),
      })),
    { lizenz: "Apache-2.0", name: "Tesseract OCR", pakete: ["Tesseract", "glyphless.ttf (Schrift der Textebene, aus Tesseract)"], text: lesen("bibliotheken/tesseract/LICENSE-tesseract") },
    { lizenz: "Apache-2.0", name: "Tesseract-Sprachdaten (tessdata)", pakete: ["tessdata deu, eng"], text: lesen("bibliotheken/tesseract/LICENSE-tessdata") },
    { lizenz: "BSD-2-Clause", name: "Leptonica", pakete: ["Leptonica"], text: lesen("bibliotheken/tesseract/LICENSE-leptonica") },
    {
      lizenz: "BSD-3-Clause",
      name: "SQLCipher",
      pakete: ["SQLCipher (sqlcipher-src), verschlüsseltes SQLite. SQLite selbst ist gemeinfrei."],
      text: readFileSync(join(sqlcipher, "sqlcipher/LICENSE-sqlcipher"), "utf8"),
    },
    {
      lizenz: "LibTomCrypt",
      name: "LibTomCrypt",
      pakete: ["LibTomCrypt (in sqlcipher-src)"],
      text: readFileSync(join(sqlcipher, "sqlcipher/LICENSE-libtomcrypt"), "utf8"),
    },
    { lizenz: "MIT", name: "onlineonly", pakete: ["onlineonly 0.1.3 (Zurückstellen auf „nur online“ in der Dropbox, beigelegtes Werkzeug)"], text: lesen("bibliotheken/onlineonly/LICENSE") },
    { lizenz: "Bitstream-Vera", name: "DejaVu Sans Mono", pakete: ["DejaVuSansMono.ttf (Vorschau von Textdateien)"], text: lesen("crates/registerwerk-core/schrift/LICENSE-DejaVu.txt") },
  ];
  return zusammenfassen(eintraege);
}

function main() {
  const [quelle, ziel, sqlcipher] = process.argv.slice(2);
  if (!quelle || !ziel || !sqlcipher) {
    console.error("Aufruf: node scripts/lizenzen.mjs <rust.json> <ziel.html> <Ordner von sqlcipher-src>");
    process.exit(2);
  }
  const projekt = fileURLToPath(new URL("..", import.meta.url));
  const version = JSON.parse(readFileSync(join(projekt, "package.json"), "utf8")).version;
  const about = JSON.parse(readFileSync(quelle, "utf8"));
  const lock = JSON.parse(readFileSync(join(projekt, "package-lock.json"), "utf8"));

  const npm = npmPakete(lock).map((p) => {
    const text = lizenzdatei(join(projekt, p.pfad));
    if (!text) throw new Error(`Keine Lizenzdatei für ${p.name} ${p.version} (npm ci ausgeführt?)`);
    return { lizenz: p.lizenz, name: p.lizenz, pakete: [`${p.name} ${p.version}`], text };
  });

  const html = seiteBauen(version, [
    {
      titel: "Oberfläche (npm)",
      einleitung: "JavaScript-Bibliotheken, die in die Oberfläche von Registerwerk eingebaut sind.",
      gruppen: zusammenfassen(npm),
    },
    {
      titel: "PDF, Texterkennung und Schriften",
      einleitung: "C- und C++-Bibliotheken sowie Schriften, die Registerwerk mitbringt.",
      gruppen: weitere(projekt, sqlcipher),
    },
    {
      titel: "Rust-Bibliotheken (Crates)",
      einleitung: "Bibliotheken, die in das Programm übersetzt sind, darunter Tauri, SQLCipher, libavif und libaom.",
      gruppen: rustGruppen(about),
    },
  ]);
  writeFileSync(ziel, html);
  console.log(`${ziel}: ${Math.round(html.length / 1024)} KB`);
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) main();
