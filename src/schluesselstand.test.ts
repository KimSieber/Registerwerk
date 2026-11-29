// Tests der Anzeige der Verschlüsselung (Review M13-b355091f)
import { describe, expect, it } from "vitest";
import type { UmstellErgebnis, VerschluesselungStand } from "./api";
import { aktuelleDatei, anzeige, prozent, vollstaendig, zeichen } from "./schluesselstand";

const STAND: VerschluesselungStand = {
  index: "unverschluesselt",
  dateien: 30,
  verschluesselt: 0,
  unverschluesselt: 30,
  unverschluesselt_bytes: 8_000_000_000,
  unverschluesselt_liste: [],
  schluessel_hinterlegt: false,
  arbeitskopien: [],
  gesperrt: false,
};

const ergebnis = (abgebrochen: boolean): UmstellErgebnis => ({ dauer_ms: 1, dateien: 30, bytes: 1, abgebrochen });

describe("Schlüssel eingeben", () => {
  const schluessel = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeef0";

  it("zählt Zeichen ohne Leerraum und Bindestriche", () => {
    expect(zeichen("")).toBe(0);
    expect(zeichen("ab cd-ef\n01")).toBe(8);
    expect(zeichen(schluessel)).toBe(64);
    expect(zeichen(schluessel.match(/.{8}/g)!.join(" "))).toBe(64);
  });

  it("vollständig genau bei 64 Zeichen", () => {
    expect(vollstaendig(schluessel)).toBe(true);
    expect(vollstaendig(schluessel.slice(1))).toBe(false);
    expect(vollstaendig(schluessel + "0")).toBe(false);
    expect(vollstaendig(schluessel.match(/.{4}/g)!.join("-"))).toBe(true);
  });
});

describe("Anzeige der Verschlüsselung", () => {
  it("unverschlüsselt ohne Schlüssel: Schritt 1", () => {
    expect(anzeige(STAND, null)).toEqual({
      offen: 30,
      fertig: false,
      marke: "unverschlüsselt",
      schritt: 1,
      knopf: "Register verschlüsseln",
    });
  });

  it("mit hinterlegtem Schlüssel: Schritt 2", () => {
    expect(anzeige({ ...STAND, schluessel_hinterlegt: true }, null).schritt).toBe(2);
  });

  it("teilweise verschlüsselt: fortsetzen", () => {
    const a = anzeige({ ...STAND, schluessel_hinterlegt: true, verschluesselt: 12, unverschluesselt: 18 }, null);
    expect(a).toMatchObject({ offen: 18, marke: "teilweise", schritt: 2, knopf: "Verschlüsseln fortsetzen" });
  });

  it("angehaltener Lauf: weiter offen und fortsetzen", () => {
    const a = anzeige({ ...STAND, schluessel_hinterlegt: true }, ergebnis(true));
    expect(a).toMatchObject({ offen: 30, fertig: false, knopf: "Verschlüsseln fortsetzen" });
  });

  it("nach einem vollständigen Lauf fertig, auch bevor der neue Stand da ist", () => {
    const a = anzeige({ ...STAND, schluessel_hinterlegt: true }, ergebnis(false));
    expect(a).toMatchObject({ offen: 0, fertig: true, marke: "verschlüsselt", schritt: null });
  });

  it("alles verschlüsselt", () => {
    const a = anzeige({ ...STAND, verschluesselt: 30, unverschluesselt: 0, schluessel_hinterlegt: true }, null);
    expect(a).toMatchObject({ fertig: true, marke: "verschlüsselt", schritt: null });
  });

  it("ohne Dateien nicht fertig", () => {
    const a = anzeige({ ...STAND, dateien: 0, unverschluesselt: 0 }, null);
    expect(a).toMatchObject({ fertig: false, marke: "unverschlüsselt", schritt: null });
  });
});

describe("Fortschritt der Umstellung", () => {
  it("aktuelle Datei höchstens die letzte", () => {
    expect(aktuelleDatei({ erledigt: 0, gesamt: 30, datei: "" })).toBe(1);
    expect(aktuelleDatei({ erledigt: 30, gesamt: 30, datei: "" })).toBe(30);
  });

  it("Prozent, ohne Angabe 0", () => {
    expect(prozent(null)).toBe(0);
    expect(prozent({ erledigt: 0, gesamt: 0, datei: "" })).toBe(0);
    expect(prozent({ erledigt: 15, gesamt: 30, datei: "" })).toBe(50);
  });
});
