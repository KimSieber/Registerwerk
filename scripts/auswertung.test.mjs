// Tests der Auswertung: `node --test scripts/` (ohne weitere Abhängigkeiten)
import assert from "node:assert/strict";
import { describe, it } from "node:test";

import {
  abdeckungOberflaeche,
  buildAuswerten,
  grenzePruefen,
  oberflaecheAuswerten,
  ohneFarben,
  rustAuswerten,
  zusammenfassen,
} from "./auswertung.mjs";

const RUST_GRUEN = `
running 3 tests
test a ... ok
test result: ok. 138 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 9.10s
test result: ok. 5 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.20s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
Filename                                     Regions    Missed Regions     Cover   Functions  Missed Functions  Executed       Lines      Missed Lines     Cover    Branches   Missed Branches     Cover
-----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
crates/registerwerk-core/src/ablauf.rs           400               40    90.00%          50                 5    90.00%         600                60    90.00%           0                 0         -
crates/registerwerk-core/src/register.rs         600               60    90.00%          50                 0   100.00%         400                 0   100.00%           0                 0         -
crates/registerwerk-ocr/src/lib.rs               100               50    50.00%          10                 5    50.00%         200               100    50.00%           0                 0         -
-----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
TOTAL                                           1100              150    86.36%         110                10    90.91%        1200               160    86.67%           0                 0         -
`;

const RUST_ROT = `
test ablauf::tests::eins ... FAILED
test ablauf::tests::zwei ... FAILED
test result: FAILED. 136 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.14s
error: test failed, to rerun pass \`-p registerwerk-core --lib\`
`;

const KOMPILIERT_NICHT = `
error[E0425]: cannot find value \`x\` in this scope
error: could not compile \`registerwerk-core\` (lib) due to 1 previous error
`;

const LOGS = {
  build: "target/pruefen/build.log",
  rust: "target/pruefen/rust.log",
  huelle: "target/pruefen/huelle.log",
  oberflaeche: "target/pruefen/oberflaeche.log",
};

// Bericht von Vitest (--reporter=json), gekürzt auf die gelesenen Felder
const WURZEL = "/Users/x/Registerwerk";
const datei = (name, status, tests, message = "") => ({
  name: `${WURZEL}/${name}`,
  status,
  message,
  assertionResults: tests.map(([titel, st]) => ({ ancestorTitles: ["Gruppe"], title: titel, status: st })),
});
const VITEST_GRUEN = {
  numPassedTests: 46,
  numFailedTests: 0,
  numPendingTests: 0,
  numTodoTests: 0,
  testResults: [datei("src/fehler.test.ts", "passed", [["a", "passed"]])],
};
const VITEST_ROT = {
  numPassedTests: 44,
  numFailedTests: 1,
  numPendingTests: 1,
  numTodoTests: 0,
  testResults: [
    datei("src/register/auswahl.test.ts", "failed", [["zählt", "failed"], ["schaltet", "passed"]]),
    datei("src/suche/filter.test.ts", "failed", [], "SyntaxError: Unexpected token\n  at x"),
  ],
};
const ZUSAMMENFASSUNG = (zeilen, funktionen) => ({
  total: { lines: { pct: zeilen }, functions: { pct: funktionen }, branches: { pct: 100 } },
  [`${WURZEL}/src/suche/filter.ts`]: { lines: { pct: 100 }, functions: { pct: 100 } },
  [`${WURZEL}/src/fehler.ts`]: { lines: { pct: zeilen }, functions: { pct: funktionen } },
});
const oberflaeche = (code, bericht, abdeckung = null) => ({ code, bericht, abdeckung, wurzel: WURZEL });

const HUELLE_GRUEN = `
running 1 test
test vertrag::tests::bindungen_sind_aktuell ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
`;

const HUELLE_ROT = `
test vertrag::tests::bindungen_sind_aktuell ... FAILED
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.30s
`;
const ok = (ausgabe) => ({ code: 0, ausgabe });
const rot = (ausgabe) => ({ code: 1, ausgabe });

describe("Auswertung", () => {
  it("entfernt Farbzeichen, auch die des Macs", () => {
    assert.equal(ohneFarben("\x1b[32m✓\x1b[39m grün"), "✓ grün");
    const mac = "test a ... \x1b[31mFAILED\x1b(B\x1b[m\ntest result: \x1b[32mok\x1b(B\x1b[m. 60 passed; 1 failed; 0 ignored";
    const r = rustAuswerten(mac);
    assert.equal(r.bestanden, 60);
    assert.equal(r.fehler, 1);
    assert.deepEqual(r.fehlgeschlagen, ["a"]);
  });

  it("Rust grün: Summe, übersprungene, Abdeckung gesamt und je Paket", () => {
    const r = rustAuswerten(RUST_GRUEN);
    assert.equal(r.bestanden, 143);
    assert.equal(r.fehler, 0);
    assert.equal(r.ignoriert, 1);
    assert.deepEqual(r.abdeckung, { regionen: 86.36, funktionen: 90.91, zeilen: 86.67 });
    assert.deepEqual(r.jePaket, [
      { name: "registerwerk-core", funktionen: 95, zeilen: 94 },
      { name: "registerwerk-ocr", funktionen: 50, zeilen: 50 },
    ]);
  });

  it("Rust rot und Kompilierfehler", () => {
    const r = rustAuswerten(RUST_ROT);
    assert.equal(r.fehler, 2);
    assert.deepEqual(r.fehlgeschlagen, ["ablauf::tests::eins", "ablauf::tests::zwei"]);
    assert.equal(r.abdeckung, null);
    assert.equal(rustAuswerten(KOMPILIERT_NICHT).kompilierfehler, true);
  });

  it("Build: TypeScript-Fehler", () => {
    assert.deepEqual(buildAuswerten("src/a.ts(3,1): error TS2322: Typ falsch\nsonst"), ["src/a.ts(3,1): error TS2322: Typ falsch"]);
  });

  it("npm test grün", () => {
    const { text, gruen } = zusammenfassen({ rust: ok(RUST_GRUEN) }, LOGS);
    assert.equal(gruen, true);
    assert.deepEqual(text.split("\n"), [
      "═".repeat(56),
      "Registerwerk – Tests",
      "═".repeat(56),
      "Rust-Tests           ✓  143 von 143 bestanden, 1 übersprungen",
      "═".repeat(56),
      "GESAMT: ✓ GRÜN",
    ]);
  });

  it("npm run pruefen mit Abdeckung ohne Grenze (Filter): Abdeckung macht nicht rot", () => {
    const { text, gruen } = zusammenfassen({ build: ok(""), rust: ok(RUST_GRUEN) }, LOGS, { mitAbdeckung: true });
    assert.equal(gruen, true);
    assert.ok(text.includes("Build                ✓"));
    assert.ok(text.includes("Abdeckung            ·  Zeilen 86.67 % · Funktionen 90.91 % · Regionen 86.36 %"));
    assert.ok(text.includes("  registerwerk-core      Zeilen    94 % · Funktionen    95 %"));
    assert.ok(text.includes("Registerwerk – Prüfung"));
  });

  it("rot: Fehlschläge mit Namen und Protokoll", () => {
    const { text, gruen } = zusammenfassen(
      { build: rot("src/a.ts(3,1): error TS2322: Typ falsch"), rust: rot(RUST_ROT) },
      LOGS,
      { mitAbdeckung: true },
    );
    assert.equal(gruen, false);
    assert.ok(text.includes("Build                ✗  1 Fehler"));
    assert.ok(text.includes("Rust-Tests           ✗  136 von 138 bestanden, 2 fehlgeschlagen"));
    assert.ok(text.includes("Abdeckung            ·  nicht ermittelt"));
    assert.ok(text.includes("Rust:\n  ✗ ablauf::tests::eins\n  ✗ ablauf::tests::zwei\n  Einzelheiten: target/pruefen/rust.log"));
    assert.ok(text.includes("GESAMT: ✗ ROT"));
  });

  it("Tests der Hülle als eigene Zeile (v0.1.7)", () => {
    const gruen = zusammenfassen({ build: ok(""), rust: ok(RUST_GRUEN), huelle: ok(HUELLE_GRUEN) }, LOGS, { mitAbdeckung: true });
    assert.equal(gruen.gruen, true);
    assert.ok(gruen.text.includes("Tests der Hülle      ✓  1 von 1 bestanden"));
    const rot2 = zusammenfassen({ build: ok(""), rust: ok(RUST_GRUEN), huelle: rot(HUELLE_ROT) }, LOGS, { mitAbdeckung: true });
    assert.equal(rot2.gruen, false);
    assert.ok(rot2.text.includes("Tests der Hülle      ✗  0 von 1 bestanden"));
    assert.ok(rot2.text.includes("Hülle:\n  ✗ vertrag::tests::bindungen_sind_aktuell\n  Einzelheiten: target/pruefen/huelle.log"));
    assert.ok(zusammenfassen({ rust: ok(RUST_GRUEN), huelle: rot(KOMPILIERT_NICHT) }, LOGS).text.includes("Tests der Hülle      ✗  Kompilierfehler"));
    assert.ok(zusammenfassen({ rust: ok(RUST_GRUEN), huelle: rot("") }, LOGS).text.includes("keine Ergebnisse gefunden"));
  });

  it("nichts auswertbar", () => {
    assert.ok(zusammenfassen({ rust: rot(KOMPILIERT_NICHT) }, LOGS).text.includes("Rust-Tests           ✗  Kompilierfehler"));
    assert.ok(zusammenfassen({ rust: rot("") }, LOGS).text.includes("keine Ergebnisse gefunden"));
  });

  it("Grenze: Dateien unter 90 % der Zeilen oder Funktionen", () => {
    const r = rustAuswerten(RUST_GRUEN);
    assert.deepEqual(r.jeDatei.map((d) => d.name), [
      "registerwerk-core/src/ablauf.rs",
      "registerwerk-core/src/register.rs",
      "registerwerk-ocr/src/lib.rs",
    ]);
    assert.deepEqual(grenzePruefen(r.jeDatei, r.abdeckung), {
      verstoesse: ["registerwerk-ocr/src/lib.rs: Zeilen 50 % unter 90 %", "registerwerk-ocr/src/lib.rs: Funktionen 50 % unter 90 %"],
      hinweise: [],
    });
    // Mit begründeter Ausnahme grün, auch mit führendem crates/
    const ausnahme = { datei: "crates/registerwerk-ocr/src/lib.rs", zeilen: 50, funktionen: 50, grund: "C-Schnittstelle" };
    assert.deepEqual(grenzePruefen(r.jeDatei, r.abdeckung, [ausnahme]).verstoesse, []);
    assert.deepEqual(grenzePruefen(r.jeDatei, r.abdeckung, [{ ...ausnahme, zeilen: 60 }]).verstoesse, [
      "registerwerk-ocr/src/lib.rs: Zeilen 50 % unter 60 %",
    ]);
    // Ausnahme nur für Zeilen: Funktionen gelten weiter mit 90 %
    const nurZeilen = { datei: "registerwerk-ocr/src/lib.rs", zeilen: 50, grund: "x" };
    assert.deepEqual(grenzePruefen(r.jeDatei, r.abdeckung, [nurZeilen]).verstoesse, [
      "registerwerk-ocr/src/lib.rs: Funktionen 50 % unter 90 %",
    ]);
    // Funktionen in der Summe
    assert.deepEqual(grenzePruefen([], { funktionen: 89.9 }).verstoesse, ["Funktionen gesamt 89.9 % unter 90 %"]);
  });

  it("Grenze: fehlerhafte und überflüssige Ausnahmen", () => {
    const r = rustAuswerten(RUST_GRUEN);
    const g = grenzePruefen(r.jeDatei, r.abdeckung, [
      { datei: "registerwerk-core/src/gibtsnicht.rs", zeilen: 50, grund: "x" },
      { datei: "registerwerk-core/src/ablauf.rs", zeilen: 80, grund: " " },
      { datei: "registerwerk-ocr/src/lib.rs", zeilen: 95, grund: "x" },
      { datei: "registerwerk-core/src/register.rs", zeilen: 80, funktionen: 80, grund: "früher niedrig" },
      { datei: "registerwerk-core/src/ablauf.rs", grund: "ohne Grenze" },
      {},
    ]);
    assert.deepEqual(g.verstoesse, [
      "Ausnahme für unbekannte Datei: registerwerk-core/src/gibtsnicht.rs",
      "Ausnahme ohne Grund: registerwerk-core/src/ablauf.rs",
      "Ausnahme mit ungültiger Grenze: registerwerk-ocr/src/lib.rs",
      "Ausnahme mit ungültiger Grenze: registerwerk-core/src/ablauf.rs",
      "Ausnahme für unbekannte Datei: (ohne Namen)",
      "registerwerk-ocr/src/lib.rs: Zeilen 50 % unter 90 %",
      "registerwerk-ocr/src/lib.rs: Funktionen 50 % unter 90 %",
    ]);
    assert.deepEqual(g.hinweise, [
      "registerwerk-core/src/register.rs: Ausnahme für Zeilen nicht mehr nötig (100 %)",
      "registerwerk-core/src/register.rs: Ausnahme für Funktionen nicht mehr nötig (100 %)",
    ]);
  });

  it("npm run pruefen mit Grenze: rot mit Dateiliste, grün mit Ausnahme", () => {
    const rotText = zusammenfassen({ build: ok(""), rust: ok(RUST_GRUEN) }, LOGS, { mitAbdeckung: true, ausnahmen: [] });
    assert.equal(rotText.gruen, false);
    assert.ok(rotText.text.includes("Grenze 90 %          ✗  2 unter der Grenze"));
    assert.ok(rotText.text.includes("Abdeckung:\n  ✗ registerwerk-ocr/src/lib.rs: Zeilen 50 % unter 90 %"));
    const ausnahmen = [
      { datei: "registerwerk-ocr/src/lib.rs", zeilen: 50, funktionen: 50, grund: "C-Schnittstelle" },
      { datei: "registerwerk-core/src/register.rs", zeilen: 80, grund: "früher niedrig" },
    ];
    const gruen = zusammenfassen({ build: ok(""), rust: ok(RUST_GRUEN) }, LOGS, { mitAbdeckung: true, ausnahmen });
    assert.equal(gruen.gruen, true);
    assert.ok(gruen.text.includes("Grenze 90 %          ✓  alle Dateien, 2 Ausnahmen"));
    assert.ok(gruen.text.includes("  Hinweis: registerwerk-core/src/register.rs: Ausnahme für Zeilen nicht mehr nötig (100 %)"));
    // Ohne Abdeckung keine Grenze
    assert.ok(!zusammenfassen({ rust: rot(RUST_ROT) }, LOGS, { mitAbdeckung: true, ausnahmen: [] }).text.includes("Grenze"));
  });

  it("Vitest: Zahlen, Fehlschläge mit Datei und Namen, Dateien, die nicht laden (v0.1.7)", () => {
    assert.equal(oberflaecheAuswerten(null), null);
    assert.equal(oberflaecheAuswerten("kein Bericht"), null);
    assert.deepEqual(oberflaecheAuswerten(VITEST_GRUEN, WURZEL), {
      bestanden: 46,
      fehler: 0,
      ignoriert: 0,
      dateifehler: 0,
      fehlgeschlagen: [],
    });
    assert.deepEqual(oberflaecheAuswerten(VITEST_ROT, WURZEL), {
      bestanden: 44,
      fehler: 1,
      ignoriert: 1,
      dateifehler: 1,
      fehlgeschlagen: ["src/register/auswahl.test.ts › Gruppe › zählt", "src/suche/filter.test.ts: SyntaxError: Unexpected token"],
    });
    // Pfade unter Windows, Datei ohne Meldung, leerer Bericht
    const win = { testResults: [{ name: "C:\\r\\src\\a.test.ts", status: "failed" }] };
    assert.deepEqual(oberflaecheAuswerten(win, "C:\\r").fehlgeschlagen, ["src/a.test.ts: lädt nicht"]);
    assert.deepEqual(oberflaecheAuswerten({}), { bestanden: 0, fehler: 0, ignoriert: 0, dateifehler: 0, fehlgeschlagen: [] });
  });

  it("Abdeckung der Oberfläche: gesamt und je Datei, relativ und sortiert (v0.1.7)", () => {
    assert.equal(abdeckungOberflaeche(null), null);
    assert.equal(abdeckungOberflaeche({}), null);
    assert.deepEqual(abdeckungOberflaeche(ZUSAMMENFASSUNG(80, 75), WURZEL), {
      gesamt: { zeilen: 80, funktionen: 75, zweige: 100 },
      jeDatei: [
        { name: "src/fehler.ts", zeilen: 80, funktionen: 75 },
        { name: "src/suche/filter.ts", zeilen: 100, funktionen: 100 },
      ],
    });
    assert.deepEqual(abdeckungOberflaeche({ total: {} }).gesamt, { zeilen: null, funktionen: null, zweige: null });
  });

  it("npm test: Tests der Oberfläche als eigene Zeile (v0.1.7)", () => {
    const gruen = zusammenfassen({ rust: ok(RUST_GRUEN), oberflaeche: oberflaeche(0, VITEST_GRUEN) }, LOGS);
    assert.equal(gruen.gruen, true);
    assert.ok(gruen.text.includes("Tests der Oberfläche ✓  46 von 46 bestanden"));
    assert.ok(!gruen.text.includes("Abdeckung Oberfläche"));

    const rotText = zusammenfassen({ rust: ok(RUST_GRUEN), oberflaeche: oberflaeche(1, VITEST_ROT) }, LOGS);
    assert.equal(rotText.gruen, false);
    assert.ok(rotText.text.includes("Tests der Oberfläche ✗  44 von 45 bestanden, 1 fehlgeschlagen, 1 Datei lädt nicht, 1 übersprungen"));
    assert.ok(
      rotText.text.includes(
        "Oberfläche:\n  ✗ src/register/auswahl.test.ts › Gruppe › zählt\n  ✗ src/suche/filter.test.ts: SyntaxError: Unexpected token\n  Einzelheiten: target/pruefen/oberflaeche.log",
      ),
    );

    const zweiDateien = { ...VITEST_GRUEN, testResults: [datei("a.test.ts", "failed", []), datei("b.test.ts", "failed", [])] };
    assert.ok(zusammenfassen({ rust: ok(RUST_GRUEN), oberflaeche: oberflaeche(1, zweiDateien) }, LOGS).text.includes("2 Dateien laden nicht"));
    assert.ok(zusammenfassen({ rust: ok(RUST_GRUEN), oberflaeche: oberflaeche(1, null) }, LOGS).text.includes("Tests der Oberfläche ✗  kein Bericht"));
    const leer = { ...VITEST_GRUEN, numPassedTests: 0, testResults: [] };
    assert.ok(zusammenfassen({ rust: ok(RUST_GRUEN), oberflaeche: oberflaeche(0, leer) }, LOGS).text.includes("keine Ergebnisse gefunden"));
    // Exit-Code rot trotz grünem Bericht
    assert.equal(zusammenfassen({ rust: ok(RUST_GRUEN), oberflaeche: oberflaeche(1, VITEST_GRUEN) }, LOGS).gruen, false);
  });

  it("npm run pruefen: Abdeckung der Oberfläche unter derselben Grenze (v0.1.7)", () => {
    const ausnahmen = [{ datei: "registerwerk-ocr/src/lib.rs", zeilen: 50, funktionen: 50, grund: "C-Schnittstelle" }];
    const teile = (abdeckung) => ({ build: ok(""), rust: ok(RUST_GRUEN), oberflaeche: oberflaeche(0, VITEST_GRUEN, abdeckung) });

    const gruen = zusammenfassen(teile(ZUSAMMENFASSUNG(95, 100)), LOGS, { mitAbdeckung: true, ausnahmen });
    assert.equal(gruen.gruen, true);
    assert.ok(gruen.text.includes("Abdeckung Oberfläche ·  Zeilen 95 % · Funktionen 100 % · Zweige 100 %"));
    assert.ok(gruen.text.includes("Grenze 90 %          ✓  alle Dateien, 1 Ausnahme"));

    const rotText = zusammenfassen(teile(ZUSAMMENFASSUNG(80, 75)), LOGS, { mitAbdeckung: true, ausnahmen });
    assert.equal(rotText.gruen, false);
    assert.ok(rotText.text.includes("  ✗ src/fehler.ts: Zeilen 80 % unter 90 %\n  ✗ src/fehler.ts: Funktionen 75 % unter 90 %"));

    // Eine Ausnahme für eine Datei der Oberfläche gilt wie für Rust
    const mitAusnahme = [...ausnahmen, { datei: "src/fehler.ts", zeilen: 80, funktionen: 75, grund: "Test" }];
    assert.equal(zusammenfassen(teile(ZUSAMMENFASSUNG(80, 75)), LOGS, { mitAbdeckung: true, ausnahmen: mitAusnahme }).gruen, true);

    // Grüne Tests ohne Messung sind rot, rote Tests nicht noch einmal
    const ohne = zusammenfassen(teile(null), LOGS, { mitAbdeckung: true, ausnahmen });
    assert.equal(ohne.gruen, false);
    assert.ok(ohne.text.includes("Abdeckung Oberfläche ·  nicht ermittelt"));
    assert.ok(ohne.text.includes("Abdeckung Oberfläche:\n  ✗ nicht ermittelt"));
    const rotOhne = zusammenfassen(
      { build: ok(""), rust: ok(RUST_GRUEN), oberflaeche: oberflaeche(1, VITEST_ROT) },
      LOGS,
      { mitAbdeckung: true, ausnahmen },
    );
    assert.ok(!rotOhne.text.includes("Abdeckung Oberfläche:"));
  });

  it("mit Farbe", () => {
    const t = zusammenfassen({ rust: rot(RUST_ROT) }, LOGS, { farbe: true }).text;
    assert.ok(t.includes("\x1b[1m\x1b[31mGESAMT: ✗ ROT\x1b[0m"));
    assert.equal(ohneFarben(t), zusammenfassen({ rust: rot(RUST_ROT) }, LOGS).text);
  });
});
