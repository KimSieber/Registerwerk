// Auswertung der Ausgaben von `npm test` und `npm run pruefen` (Build, cargo test,
// cargo llvm-cov, Vitest) zu einer Zusammenfassung auf einen Blick. Nach dem Vorbild von
// Stellwerk. Reine Funktionen, getestet in auswertung.test.mjs. Das Starten der
// Befehle übernimmt pruefen.mjs.
//
// Grenze der Abdeckung (v0.1.2, Kim): je Datei mindestens 90 % der Zeilen und
// 90 % der Funktionen. 100 % ist kein Ziel. Ausnahmen nur mit Grund in
// scripts/abdeckung-ausnahmen.json. Unter der Grenze ist die Prüfung rot.
// Seit v0.1.7 gilt sie auch für die Dateien der Oberfläche, die Vitest misst.

/** Farb- und Steuerzeichen (ANSI) entfernen, auch die Zeichensatz-Umschaltung der
 *  Rust-Testprogramme (`\x0f` unter Linux, `ESC ( B` auf dem Mac). */
export function ohneFarben(text) {
  // eslint-disable-next-line no-control-regex
  return text.replace(/\x1b\[[0-9;?]*[A-Za-z]/g, "").replace(/\x1b[()][A-Za-z0-9]/g, "").replace(/[\x0e\x0f]/g, "");
}

const prozent = (s) => (s === "-" ? null : Number(s.replace("%", "")));

/** Eine Zeile der Tabelle von llvm-cov: Name, dann je drei Spalten für Regionen,
 *  Funktionen, Zeilen (und Zweige): Anzahl, fehlend, Prozent. */
function tabellenZeile(zeile) {
  const t = zeile.trim().split(/\s+/);
  if (t.length < 10) return null;
  const zahl = (i) => Number(t[i]);
  if ([1, 2, 4, 5, 7, 8].some((i) => Number.isNaN(zahl(i)))) return null;
  return {
    name: t[0],
    regionen: [zahl(1), zahl(2)],
    funktionen: [zahl(4), zahl(5)],
    zeilen: [zahl(7), zahl(8)],
    prozent: { regionen: prozent(t[3]), funktionen: prozent(t[6]), zeilen: prozent(t[9]) },
  };
}

/** Grenze der Abdeckung in Prozent: Zeilen und Funktionen je Datei. */
export const GRENZE = 90;

/** Name einer Datei wie in den Ausnahmen: ohne führendes `crates/`. */
const dateiname = (name) => name.replace(/^crates\//, "");

const quote = ([gesamt, fehlend]) => (gesamt === 0 ? null : Math.round(((gesamt - fehlend) / gesamt) * 1000) / 10);

/**
 * Ausgabe von cargo test oder cargo llvm-cov: Summe über alle Testprogramme,
 * fehlgeschlagene Tests, Abdeckung gesamt und je Paket.
 */
export function rustAuswerten(roh) {
  const text = ohneFarben(roh);
  let bestanden = 0;
  let fehler = 0;
  let ignoriert = 0;
  for (const m of text.matchAll(/test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored/g)) {
    bestanden += Number(m[1]);
    fehler += Number(m[2]);
    ignoriert += Number(m[3]);
  }
  const fehlgeschlagen = [...new Set([...text.matchAll(/^test (\S+) \.\.\. FAILED$/gm)].map((m) => m[1]))];
  const kompilierfehler = /^error(\[E\d+\])?: /m.test(text) && bestanden + fehler === 0;

  let abdeckung = null;
  const pakete = new Map();
  const jeDatei = [];
  const totalZeile = text.match(/^TOTAL\s+.+$/m)?.[0];
  if (totalZeile) {
    const t = tabellenZeile(totalZeile);
    abdeckung = t ? t.prozent : null;
    for (const z of text.split("\n")) {
      const zeile = tabellenZeile(z);
      if (!zeile || zeile.name === "TOTAL" || zeile.name === "Filename") continue;
      jeDatei.push({ name: dateiname(zeile.name), zeilen: zeile.prozent.zeilen, funktionen: zeile.prozent.funktionen });
      // Pfade relativ zum Workspace: crates/<paket>/…, sonst der erste Ordner
      const teile = zeile.name.split("/");
      const paket = teile[0] === "crates" && teile.length > 2 ? teile[1] : teile[0];
      const p = pakete.get(paket) ?? { funktionen: [0, 0], zeilen: [0, 0] };
      p.funktionen = [p.funktionen[0] + zeile.funktionen[0], p.funktionen[1] + zeile.funktionen[1]];
      p.zeilen = [p.zeilen[0] + zeile.zeilen[0], p.zeilen[1] + zeile.zeilen[1]];
      pakete.set(paket, p);
    }
  }
  const jePaket = [...pakete.entries()]
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([name, p]) => ({ name, funktionen: quote(p.funktionen), zeilen: quote(p.zeilen) }));
  return { bestanden, fehler, ignoriert, fehlgeschlagen, kompilierfehler, abdeckung, jePaket, jeDatei };
}

/**
 * Prüft die Grenze (v0.1.2). `ausnahmen`: Einträge aus abdeckung-ausnahmen.json
 * mit `datei`, `grund` und einer eigenen Grenze in % für `zeilen`, `funktionen`
 * oder beides.
 *
 * - `verstoesse`: Dateien unter ihrer Grenze, fehlerhafte Ausnahmen. Sie machen
 *   die Prüfung rot.
 * - `hinweise`: Ausnahmen, die nicht mehr nötig sind. Sie machen nicht rot.
 */
export function grenzePruefen(jeDatei, abdeckung, ausnahmen = []) {
  const ARTEN = [
    ["zeilen", "Zeilen"],
    ["funktionen", "Funktionen"],
  ];
  const verstoesse = [];
  const hinweise = [];
  const bekannt = new Map(jeDatei.map((d) => [d.name, d]));
  const eigene = new Map();
  for (const a of ausnahmen) {
    const name = dateiname(String(a?.datei ?? ""));
    const grenzen = ARTEN.filter(([art]) => a?.[art] !== undefined);
    if (!bekannt.has(name)) verstoesse.push(`Ausnahme für unbekannte Datei: ${name || "(ohne Namen)"}`);
    else if (!String(a.grund ?? "").trim()) verstoesse.push(`Ausnahme ohne Grund: ${name}`);
    else if (grenzen.length === 0 || grenzen.some(([art]) => typeof a[art] !== "number" || a[art] >= GRENZE)) {
      verstoesse.push(`Ausnahme mit ungültiger Grenze: ${name}`);
    } else eigene.set(name, a);
  }
  for (const d of jeDatei) {
    for (const [art, text] of ARTEN) {
      const eigen = eigene.get(d.name)?.[art];
      const grenze = eigen ?? GRENZE;
      if (d[art] !== null && d[art] < grenze) verstoesse.push(`${d.name}: ${text} ${pz(d[art])} unter ${grenze} %`);
      else if (eigen !== undefined && d[art] >= GRENZE) {
        hinweise.push(`${d.name}: Ausnahme für ${text} nicht mehr nötig (${pz(d[art])})`);
      }
    }
  }
  if (abdeckung?.funktionen != null && abdeckung.funktionen < GRENZE) {
    verstoesse.push(`Funktionen gesamt ${pz(abdeckung.funktionen)} unter ${GRENZE} %`);
  }
  return { verstoesse, hinweise };
}

/** Pfad relativ zum Projektordner `wurzel`, mit `/` auch unter Windows. */
function relativ(pfad, wurzel) {
  const p = String(pfad ?? "").replace(/\\/g, "/");
  const w = String(wurzel ?? "").replace(/\\/g, "/").replace(/\/?$/, "/");
  return wurzel && p.startsWith(w) ? p.slice(w.length) : p;
}

/**
 * Bericht von Vitest (`--reporter=json`, v0.1.7). Fehlgeschlagene Tests mit Datei und Namen.
 * Eine Testdatei, die nicht lädt, zählt als Fehler mit ihrer ersten Meldungszeile. Ohne Bericht
 * `null`.
 */
export function oberflaecheAuswerten(bericht, wurzel = "") {
  if (!bericht || typeof bericht !== "object") return null;
  const fehlgeschlagen = [];
  let dateifehler = 0;
  for (const datei of bericht.testResults ?? []) {
    const name = relativ(datei.name, wurzel);
    const fehler = (datei.assertionResults ?? []).filter((a) => a.status === "failed");
    for (const a of fehler) fehlgeschlagen.push([name, ...(a.ancestorTitles ?? []), a.title].join(" › "));
    if (fehler.length === 0 && datei.status === "failed") {
      dateifehler += 1;
      fehlgeschlagen.push(`${name}: ${String(datei.message ?? "").trim().split("\n")[0] || "lädt nicht"}`);
    }
  }
  return {
    bestanden: bericht.numPassedTests ?? 0,
    fehler: bericht.numFailedTests ?? 0,
    ignoriert: (bericht.numPendingTests ?? 0) + (bericht.numTodoTests ?? 0),
    dateifehler,
    fehlgeschlagen,
  };
}

/**
 * Abdeckung der Oberfläche aus `coverage-summary.json` von Vitest (v0.1.7): gesamt und je Datei,
 * Namen relativ zum Projektordner wie `src/fehler.ts`. Ohne Bericht `null`.
 */
export function abdeckungOberflaeche(summary, wurzel = "") {
  if (!summary?.total) return null;
  const p = (eintrag, art) => eintrag?.[art]?.pct ?? null;
  const jeDatei = Object.entries(summary)
    .filter(([name]) => name !== "total")
    .map(([name, e]) => ({ name: relativ(name, wurzel), zeilen: p(e, "lines"), funktionen: p(e, "functions") }))
    .sort((a, b) => a.name.localeCompare(b.name));
  const t = summary.total;
  return { gesamt: { zeilen: p(t, "lines"), funktionen: p(t, "functions"), zweige: p(t, "branches") }, jeDatei };
}

/** TypeScript-Fehler aus dem Build (`datei(z,s): error TS…`). */
export function buildAuswerten(roh) {
  return [...ohneFarben(roh).matchAll(/^(.+: error TS\d+: .+)$/gm)].map((m) => m[1].trim());
}

const GRUEN = "\x1b[32m";
const ROT = "\x1b[31m";
const LEISE = "\x1b[2m";
const FETT = "\x1b[1m";
const AUS = "\x1b[0m";

const pz = (p) => (p === null || p === undefined ? "–" : `${p} %`);

/** Breite der Namen in der Zusammenfassung */
const BREITE = 20;

/**
 * Zusammenfassung als Text. `teile`: je vorhandenem Teil (`build`, `rust`, `huelle`,
 * `oberflaeche`) Exit-Code und Ausgabe, bei `oberflaeche` statt der Ausgabe `bericht` (JSON von
 * Vitest), `abdeckung` (coverage-summary.json) und `wurzel` (Projektordner). `logs`: Protokolldatei je Teil. `mitAbdeckung`: Lauf mit llvm-cov.
 * `ausnahmen`: mit einer Liste (auch leer) wird die Grenze geprüft, ohne nicht
 * (Lauf mit Filter oder einzelnem Paket).
 */
export function zusammenfassen(teile, logs, { farbe = false, mitAbdeckung = false, ausnahmen = null } = {}) {
  const zeilen = [];
  const fehlerListe = [];
  const f = (ok, text) => (farbe ? `${ok ? GRUEN : ROT}${text}${AUS}` : text);
  const leise = (text) => (farbe ? `${LEISE}${text}${AUS}` : text);
  const teil = (ok, name, text) => zeilen.push(f(ok, `${name.padEnd(BREITE)} ${ok ? "✓" : "✗"}  ${text}`.trimEnd()));

  if (teile.build) {
    const tsFehler = buildAuswerten(teile.build.ausgabe);
    const ok = teile.build.code === 0;
    teil(ok, "Build", ok ? "" : `${tsFehler.length || "?"} Fehler`);
    if (!ok) fehlerListe.push(["Build", tsFehler, logs.build]);
  }

  const r = rustAuswerten(teile.rust.ausgabe);
  const gesamt = r.bestanden + r.fehler;
  const testsOk = teile.rust.code === 0 && gesamt > 0 && r.fehler === 0;
  const zusatz = r.ignoriert > 0 ? `, ${r.ignoriert} übersprungen` : "";
  teil(
    testsOk,
    "Rust-Tests",
    r.kompilierfehler
      ? "Kompilierfehler"
      : gesamt > 0
        ? `${r.bestanden} von ${gesamt} bestanden${r.fehler > 0 ? `, ${r.fehler} fehlgeschlagen` : ""}${zusatz}`
        : "keine Ergebnisse gefunden",
  );
  if (!testsOk) fehlerListe.push(["Rust", r.fehlgeschlagen, logs.rust]);

  // Tests der Hülle ohne Messung (v0.1.7, nur `npm run pruefen`)
  if (teile.huelle) {
    const h = rustAuswerten(teile.huelle.ausgabe);
    const n = h.bestanden + h.fehler;
    const ok = teile.huelle.code === 0 && n > 0 && h.fehler === 0;
    teil(
      ok,
      "Tests der Hülle",
      h.kompilierfehler ? "Kompilierfehler" : n > 0 ? `${h.bestanden} von ${n} bestanden` : "keine Ergebnisse gefunden",
    );
    if (!ok) fehlerListe.push(["Hülle", h.fehlgeschlagen, logs.huelle]);
  }

  // Tests der Oberfläche mit Vitest (v0.1.7)
  const o = teile.oberflaeche ? oberflaecheAuswerten(teile.oberflaeche.bericht, teile.oberflaeche.wurzel) : null;
  let oberflaecheOk = false;
  if (teile.oberflaeche) {
    const n = o ? o.bestanden + o.fehler : 0;
    const ok = teile.oberflaeche.code === 0 && o !== null && n > 0 && o.fehler === 0 && o.dateifehler === 0;
    const zusatz = o && o.ignoriert > 0 ? `, ${o.ignoriert} übersprungen` : "";
    const dateien = o && o.dateifehler > 0 ? `, ${o.dateifehler} ${o.dateifehler === 1 ? "Datei lädt" : "Dateien laden"} nicht` : "";
    teil(
      ok,
      "Tests der Oberfläche",
      !o
        ? "kein Bericht"
        : n > 0 || o.dateifehler > 0
          ? `${o.bestanden} von ${n} bestanden${o.fehler > 0 ? `, ${o.fehler} fehlgeschlagen` : ""}${dateien}${zusatz}`
          : "keine Ergebnisse gefunden",
    );
    oberflaecheOk = ok;
    if (!ok) fehlerListe.push(["Oberfläche", o?.fehlgeschlagen ?? [], logs.oberflaeche]);
  }

  if (mitAbdeckung) {
    const a = r.abdeckung;
    zeilen.push(
      `${"Abdeckung".padEnd(BREITE)} ·  ${
        a ? `Zeilen ${pz(a.zeilen)} · Funktionen ${pz(a.funktionen)} · Regionen ${pz(a.regionen)}` : "nicht ermittelt"
      }`,
    );
    for (const p of r.jePaket) {
      zeilen.push(leise(`  ${p.name.padEnd(22)} Zeilen ${pz(p.zeilen).padStart(7)} · Funktionen ${pz(p.funktionen).padStart(7)}`));
    }
    // Abdeckung der Oberfläche (v0.1.7)
    const ao = teile.oberflaeche ? abdeckungOberflaeche(teile.oberflaeche.abdeckung, teile.oberflaeche.wurzel) : null;
    if (teile.oberflaeche) {
      zeilen.push(
        `${"Abdeckung Oberfläche".padEnd(BREITE)} ·  ${
          ao
            ? `Zeilen ${pz(ao.gesamt.zeilen)} · Funktionen ${pz(ao.gesamt.funktionen)} · Zweige ${pz(ao.gesamt.zweige)}`
            : "nicht ermittelt"
        }`,
      );
      // Grüne Tests ohne Messung: die Grenze ließe sich nicht prüfen
      if (!ao && oberflaecheOk) fehlerListe.push(["Abdeckung Oberfläche", ["nicht ermittelt"], logs.oberflaeche]);
    }
    if (a && ausnahmen) {
      const g = grenzePruefen([...r.jeDatei, ...(ao?.jeDatei ?? [])], a, ausnahmen);
      const ok = g.verstoesse.length === 0;
      const eigene = ausnahmen.length > 0 ? `, ${ausnahmen.length} ${ausnahmen.length === 1 ? "Ausnahme" : "Ausnahmen"}` : "";
      teil(ok, `Grenze ${GRENZE} %`, ok ? `alle Dateien${eigene}` : `${g.verstoesse.length} unter der Grenze`);
      for (const h of g.hinweise) zeilen.push(leise(`  Hinweis: ${h}`));
      if (!ok) fehlerListe.push(["Abdeckung", g.verstoesse, logs.rust]);
    }
  }

  const gruen = fehlerListe.length === 0;
  const strich = "═".repeat(56);
  const schluss = `GESAMT: ${gruen ? "✓ GRÜN" : "✗ ROT"}`;
  const aus = [strich, mitAbdeckung ? "Registerwerk – Prüfung" : "Registerwerk – Tests", strich, ...zeilen, strich];
  aus.push(farbe ? `${FETT}${f(gruen, schluss)}` : schluss);
  for (const [name, liste, log] of fehlerListe) {
    aus.push("", `${name}:`);
    for (const t of liste) aus.push(f(false, `  ✗ ${t}`));
    aus.push(`  Einzelheiten: ${log}`);
  }
  return { text: aus.join("\n"), gruen };
}
