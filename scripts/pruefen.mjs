// `npm test` und `npm run pruefen` (nach dem Vorbild von Stellwerk).
//
//   npm test          cargo test über den ganzen Workspace und die Tests der
//                     Oberfläche (Vitest), danach die Zusammenfassung
//   npm run pruefen   Build der Oberfläche, Rust-Tests mit Abdeckung (cargo llvm-cov),
//                     Tests der Hülle und Tests der Oberfläche mit Abdeckung
//
// Die Ausgabe läuft wie gewohnt mit und wird zusätzlich in target/pruefen/*.log
// gesichert. Alle Teile laufen auch dann, wenn ein früherer rot ist, damit die
// Zusammenfassung vollständig ist. Exit-Code 1, wenn etwas rot ist.
// Weitere Argumente gehen an cargo, etwa `npm test -- ablauf` für einen Filter.
// Die Tests der Oberfläche laufen immer vollständig.

import { spawn } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

import { zusammenfassen } from "./auswertung.mjs";

const ORDNER = "target/pruefen";
const mitAbdeckung = process.argv[2] === "--abdeckung";
// Weitere Argumente einzeln, ohne Shell (v0.1.4)
const weitere = process.argv.slice(mitAbdeckung ? 3 : 2);
// Mit `-p paket` nur dieses Paket, sonst der ganze Workspace
const umfang = weitere.some((a) => a === "-p" || a === "--package") ? [] : ["--workspace"];

// Hülle und Werkzeuge zählen nicht zur Abdeckung
const OHNE = "(src-tauri/|tools/)";
// Die Hülle hat seit v0.1.7 einen Test (bindungen_sind_aktuell). Ihr
// Testprogramm bindet den Kern ein, ohne ihn auszuführen: llvm-cov zählte
// diese Kopien als nie aufgerufene Funktionen. Unter llvm-cov bleibt die
// Hülle deshalb außen vor, ihre Tests laufen danach ohne Messung.
const OHNE_HUELLE = umfang.length > 0 ? ["--exclude", "registerwerk"] : [];
// cargo llvm-cov sucht die Testprogramme im ganzen Messordner, auch alte. Ein
// Programm der Hülle aus einem früheren Lauf würde mitgezählt. Gelöscht werden
// nur `registerwerk` und `registerwerk-<hash>`, nie die Pakete des Kerns.
const MESSORDNER = "target/cargo/llvm-cov-target";
const HUELLE = /^registerwerk(-[0-9a-f]{16})?(\.exe|\.d|\.pdb)?$/;

/** Entfernt Programme der Hülle aus dem Messordner (v0.1.7). */
function huelleAusMessordner() {
  for (const ordner of ["debug", join("debug", "deps")].map((o) => join(MESSORDNER, o))) {
    if (!existsSync(ordner)) continue;
    for (const name of readdirSync(ordner)) {
      if (HUELLE.test(name)) rmSync(join(ordner, name), { force: true });
    }
  }
}
// Tests der Oberfläche mit Vitest (v0.1.7). Der JSON-Bericht ersetzt das
// Lesen der Konsolenausgabe, die Abdeckung schreibt Vitest nach
// vitest.config.ts in OBERFLAECHE_ABDECKUNG.
const OBERFLAECHE_BERICHT = `${ORDNER}/oberflaeche.json`;
const OBERFLAECHE_ABDECKUNG = `${ORDNER}/oberflaeche/coverage-summary.json`;
const OBERFLAECHE = [
  "oberflaeche",
  "Tests der Oberfläche",
  "npx",
  ["vitest", "run", ...(mitAbdeckung ? ["--coverage"] : []), "--reporter=default", "--reporter=json", `--outputFile.json=${OBERFLAECHE_BERICHT}`],
];

/** Liest eine JSON-Datei, `null`, wenn es sie nicht gibt oder sie nicht lesbar ist. */
function jsonLesen(datei) {
  try {
    return JSON.parse(readFileSync(datei, "utf8"));
  } catch {
    return null;
  }
}

// [Schlüssel, Name, Programm, Argumente]
const TEILE = mitAbdeckung
  ? [
      ["build", "Build", "npm", ["run", "build"]],
      // Erstes `--color always`: cargo und llvm-cov, zweites: die Testprogramme
      ["rust", "Rust-Tests mit Abdeckung", "cargo", ["llvm-cov", ...umfang, ...OHNE_HUELLE, "--ignore-filename-regex", OHNE, "--color", "always", ...weitere, "--", "--color", "always"]],
      ...(OHNE_HUELLE.length > 0
        ? [["huelle", "Tests der Hülle", "cargo", ["test", "-p", "registerwerk", "--color", "always", "--", "--color", "always"]]]
        : []),
      OBERFLAECHE,
    ]
  : [["rust", "Rust-Tests", "cargo", ["test", ...umfang, "--color", "always", ...weitere, "--", "--color", "always"]], OBERFLAECHE];

/**
 * Startet `programm` mit `argumente` ohne Shell (v0.1.4), damit Argumente nie als Shell-Befehl
 * gelesen werden. Die Ausgabe läuft mit, außer bei `leise`, und kommt gesammelt zurück.
 */
function ausfuehren(programm, argumente, leise = false) {
  return new Promise((fertig) => {
    let ausgabe = "";
    const p = spawn(programm, argumente, { env: { ...process.env, FORCE_COLOR: "1", CARGO_TERM_COLOR: "always" } });
    p.on("error", (f) => fertig({ code: 1, ausgabe: ausgabe + String(f) }));
    const mit = (strom) => (d) => {
      ausgabe += d;
      if (!leise) strom.write(d);
    };
    p.stdout.on("data", mit(process.stdout));
    p.stderr.on("data", mit(process.stderr));
    p.on("close", (code) => fertig({ code: code ?? 1, ausgabe }));
  });
}

mkdirSync(ORDNER, { recursive: true });
if (mitAbdeckung && OHNE_HUELLE.length > 0) huelleAusMessordner();
// Berichte eines früheren Laufs dürfen nicht als dieser gelesen werden
for (const datei of [OBERFLAECHE_BERICHT, OBERFLAECHE_ABDECKUNG]) rmSync(datei, { force: true });
const ergebnisse = {};
const logs = {};
for (const [schluessel, name, programm, argumente] of TEILE) {
  const start = Date.now();
  console.log(`\n▶ ${name} …\n`);
  ergebnisse[schluessel] = await ausfuehren(programm, argumente);
  logs[schluessel] = `${ORDNER}/${schluessel}.log`;
  writeFileSync(logs[schluessel], ergebnisse[schluessel].ausgabe);
  const ok = ergebnisse[schluessel].code === 0 ? "✓" : "✗";
  console.log(`\n▶ ${name} ${ok} (${Math.round((Date.now() - start) / 1000)} s)`);
}

// Berichte von Vitest zur Auswertung (v0.1.7)
ergebnisse.oberflaeche.bericht = jsonLesen(OBERFLAECHE_BERICHT);
ergebnisse.oberflaeche.abdeckung = mitAbdeckung ? jsonLesen(OBERFLAECHE_ABDECKUNG) : null;
ergebnisse.oberflaeche.wurzel = resolve(".");

// Ausführlicher Bericht je Funktion (v0.1.2), um nicht abgedeckte Funktionen
// zu finden. Liest nur die Messung dieses Laufs, ohne neuen Testlauf.
if (mitAbdeckung && ergebnisse.rust.code === 0) {
  await ausfuehren(
    "cargo",
    ["llvm-cov", "report", "--json", "--ignore-filename-regex", OHNE, "--output-path", `${ORDNER}/abdeckung.json`],
    true,
  );
}

// Die Grenze gilt nur für den ganzen Workspace ohne Filter (v0.1.2)
const ausnahmen =
  mitAbdeckung && weitere.length === 0
    ? JSON.parse(readFileSync(new URL("./abdeckung-ausnahmen.json", import.meta.url), "utf8")).ausnahmen
    : null;
const { text, gruen } = zusammenfassen(ergebnisse, logs, { farbe: process.stdout.isTTY, mitAbdeckung, ausnahmen });
console.log(`\n${text}\n`);
process.exit(gruen ? 0 : 1);
