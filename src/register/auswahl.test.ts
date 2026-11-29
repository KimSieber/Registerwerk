// Tests der Auswahl im Delta-Lauf (Review M13-905ee34c): Was hier gezählt
// wird, geht an `verarbeiten` und entscheidet über Aufnehmen und Entfernen.
import { describe, expect, it } from "vitest";
import type { DeltaAntwort, DeltaDatei, OrdnerZahl } from "../api";
import {
  ENTFERNEN_FRAGEN_AB,
  etwasGewaehlt,
  gewaehlt,
  grundlage,
  haken,
  nachfragen,
  pruefdauer,
  umschalten,
} from "./auswahl";

const ordner = (pfad: string, dateien: number, nur_online = 0, entfernen = 0): OrdnerZahl => ({
  pfad,
  dateien,
  neu: dateien,
  geaendert: 0,
  nur_online,
  nur_namen: 0,
  entfernen,
});

const datei = (pfad: string, art: DeltaDatei["art"], nur_online = false): DeltaDatei => ({
  pfad,
  art,
  nur_online,
  schritte: 0,
});

// Nur die Felder, die `gewaehlt` liest
const delta = (dateien: number, nur_online: number, entfernt: number, reduziert: number) =>
  ({ uebersicht: { dateien, nur_online }, lauf: { entfernt, reduziert } }) as unknown as DeltaAntwort;

const KEINE: { ohneOnline: boolean; ohneEntfernen: boolean } = { ohneOnline: false, ohneEntfernen: false };

describe("umschalten", () => {
  it("wählt ab und wieder an", () => {
    const a = umschalten(new Set(), "A/B");
    expect([...a]).toEqual(["A/B"]);
    expect([...umschalten(a, "A/B")]).toEqual([]);
  });

  it("ein abgewählter Ordner nimmt Einträge darunter auf", () => {
    const a = umschalten(new Set(["A/B/x.pdf", "A/B/C", "A/Bx/y.pdf", "D"]), "A/B");
    expect([...a].sort()).toEqual(["A/B", "A/Bx/y.pdf", "D"]);
  });

  it("ändert die übergebene Menge nicht", () => {
    const aus = new Set(["A"]);
    umschalten(aus, "B");
    umschalten(aus, "A");
    expect([...aus]).toEqual(["A"]);
  });
});

describe("gewaehlt", () => {
  const baum = new Map([
    ["A", ordner("A", 40, 10, 5)],
    ["A/B", ordner("A/B", 15, 3, 2)],
  ]);
  const bekannt = new Map([
    ["C/online.pdf", datei("C/online.pdf", "neu", true)],
    ["C/weg.pdf", datei("C/weg.pdf", "entfernen")],
  ]);
  const d = delta(100, 20, 8, 4);

  it("ohne Delta nichts", () => {
    expect(gewaehlt(null, baum, bekannt, new Set(), KEINE)).toEqual({ dateien: 0, online: 0, entfernen: 0 });
  });

  it("ohne Abwahl alles, Entfernen samt Reduzieren", () => {
    expect(gewaehlt(d, baum, bekannt, new Set(), KEINE)).toEqual({ dateien: 100, online: 20, entfernen: 12 });
  });

  it("ein abgewählter Ordner zählt mit seinem Bestand", () => {
    expect(gewaehlt(d, baum, bekannt, new Set(["A/B"]), KEINE)).toEqual({ dateien: 85, online: 17, entfernen: 10 });
  });

  it("einzelne Dateien mit ihren Angaben, unbekannte als eine Datei", () => {
    const aus = new Set(["C/online.pdf", "C/weg.pdf", "C/unbekannt.pdf"]);
    expect(gewaehlt(d, baum, bekannt, aus, KEINE)).toEqual({ dateien: 97, online: 19, entfernen: 11 });
  });

  it("ohne „nur online“", () => {
    expect(gewaehlt(d, baum, bekannt, new Set(["A"]), { ohneOnline: true, ohneEntfernen: false })).toEqual({
      dateien: 50,
      online: 0,
      entfernen: 7,
    });
  });

  it("„Diesmal behalten“ entfernt nichts", () => {
    expect(gewaehlt(d, baum, bekannt, new Set(), { ohneOnline: false, ohneEntfernen: true }).entfernen).toBe(0);
  });
});

describe("Nachfragen und etwas zu tun", () => {
  it("fragt erst über der Grenze", () => {
    expect(nachfragen({ dateien: 0, online: 0, entfernen: ENTFERNEN_FRAGEN_AB })).toBe(false);
    expect(nachfragen({ dateien: 0, online: 0, entfernen: ENTFERNEN_FRAGEN_AB + 1 })).toBe(true);
  });

  it("etwas gewählt, wenn Dateien, Namen oder Entfernen anstehen", () => {
    const nichts = { dateien: 0, online: 0, entfernen: 0 };
    expect(etwasGewaehlt(nichts, 0)).toBe(false);
    expect(etwasGewaehlt({ ...nichts, dateien: 1 }, 0)).toBe(true);
    expect(etwasGewaehlt(nichts, 3)).toBe(true);
    expect(etwasGewaehlt({ ...nichts, entfernen: 1 }, 0)).toBe(true);
  });
});

describe("Haken eines Ordners", () => {
  const o = ordner("A", 10, 4, 2);

  it("gewählt und voll angehakt", () => {
    expect(haken(o, new Set(), false, KEINE)).toEqual({ nurName: false, an: true, teils: false, gesperrt: false });
  });

  it("abgewählt", () => {
    expect(haken(o, new Set(["A"]), false, KEINE)).toMatchObject({ an: false, teils: false, gesperrt: false });
  });

  it("Oberordner abgewählt: aus und gesperrt", () => {
    expect(haken(o, new Set(["X"]), true, KEINE)).toMatchObject({ an: false, gesperrt: true });
  });

  it("teilweise mit abgewählten Einträgen darunter, nicht mit ähnlichem Namen", () => {
    expect(haken(o, new Set(["A/b.pdf"]), false, KEINE).teils).toBe(true);
    expect(haken(o, new Set(["AB/b.pdf"]), false, KEINE).teils).toBe(false);
  });

  it("teilweise mit einem der Schalter", () => {
    expect(haken(o, new Set(), false, { ohneOnline: true, ohneEntfernen: false }).teils).toBe(true);
    expect(haken(o, new Set(), false, { ohneOnline: false, ohneEntfernen: true }).teils).toBe(true);
    const ohneBeides = ordner("A", 10);
    expect(haken(ohneBeides, new Set(), false, { ohneOnline: true, ohneEntfernen: true }).teils).toBe(false);
  });

  it("nichts mehr zu wählen: aus und gesperrt", () => {
    const nurOnline = ordner("A", 3, 3, 0);
    expect(haken(nurOnline, new Set(), false, { ohneOnline: true, ohneEntfernen: false })).toEqual({
      nurName: false,
      an: false,
      teils: false,
      gesperrt: true,
    });
    const nurEntfernen = ordner("A", 0, 0, 5);
    expect(haken(nurEntfernen, new Set(), false, { ohneOnline: false, ohneEntfernen: true })).toMatchObject({
      an: false,
      gesperrt: true,
    });
  });

  it("nur Namen: fester Haken, nichts zu wählen", () => {
    expect(haken(ordner("A", 0), new Set(), false, KEINE)).toEqual({
      nurName: true,
      an: false,
      teils: false,
      gesperrt: true,
    });
  });
});

describe("Prüfung und Verarbeiten (v0.1.8)", () => {
  it("teilt die Dauer der Prüfung auf", () => {
    expect(pruefdauer({ dateibaum_ms: 4000, dauer_ms: 300 })).toBe("in 4,3 s (Dateibaum 4 s, Register 300 ms)");
  });

  it("nennt die Grundlage von „Verarbeiten“", () => {
    expect(grundlage({ mit_pruefung: true, unberuehrt: 0, abgebrochen: false })).toBeNull();
    expect(grundlage({ mit_pruefung: true, unberuehrt: 1, abgebrochen: false })).toBe(
      "Eine Datei hat sich seit der Prüfung verändert und blieb diesmal unberührt. Die nächste Prüfung zeigt sie wieder.",
    );
    expect(grundlage({ mit_pruefung: true, unberuehrt: 1200, abgebrochen: false })).toBe(
      "1.200 Dateien haben sich seit der Prüfung verändert und blieben diesmal unberührt. Die nächste Prüfung zeigt sie wieder.",
    );
    expect(grundlage({ mit_pruefung: false, unberuehrt: 0, abgebrochen: false })).toMatch(/neu gelesen/);
    expect(grundlage({ mit_pruefung: false, unberuehrt: 0, abgebrochen: true })).toBeNull();
  });
});
