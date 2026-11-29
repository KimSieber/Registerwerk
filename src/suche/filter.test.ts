// Tests der Suchanfrage aus dem Filter (Review M13-543620a0)
import { describe, expect, it } from "vitest";
import { anfrageAus, BEREICHE, istLeer, kriterienAnzahl, LEERER_FILTER, MAX } from "./filter";

describe("Filter der Suche", () => {
  it("leer ist nur ohne Suchwort und ohne Filter, die Sortierung zählt nicht", () => {
    expect(istLeer(LEERER_FILTER)).toBe(true);
    expect(istLeer({ ...LEERER_FILTER, nachDatum: true })).toBe(true);
    expect(istLeer({ ...LEERER_FILTER, text: "   " })).toBe(true);
    expect(istLeer({ ...LEERER_FILTER, text: "Rechnung" })).toBe(false);
    expect(istLeer({ ...LEERER_FILTER, von: "2020" })).toBe(false);
    expect(istLeer({ ...LEERER_FILTER, bis: "2021-05" })).toBe(false);
    expect(istLeer({ ...LEERER_FILTER, endungen: ["pdf"] })).toBe(false);
    expect(istLeer({ ...LEERER_FILTER, ordner: "Dropbox/Belege" })).toBe(false);
    expect(istLeer({ ...LEERER_FILTER, bereich: "genau" })).toBe(true);
  });

  it("leere Felder werden null, Daten ohne Leerraum", () => {
    expect(anfrageAus(LEERER_FILTER)).toEqual({
      text: "",
      von: null,
      bis: null,
      endungen: [],
      ordner: null,
      nach_datum: false,
      max: MAX,
      bereich: "alles",
    });
    expect(anfrageAus({ ...LEERER_FILTER, von: "  ", bis: " 2021-05 " }).von).toBeNull();
    expect(anfrageAus({ ...LEERER_FILTER, bis: " 2021-05 " }).bis).toBe("2021-05");
  });

  it("übernimmt alle Kriterien", () => {
    const a = anfrageAus(
      {
        text: "  Steuer 2020 ",
        von: "2019",
        bis: "2020-12-31",
        endungen: ["pdf", "docx"],
        ordner: "Dropbox/Steuer",
        nachDatum: true,
        bereich: "name",
      },
      50,
    );
    expect(a).toEqual({
      text: "  Steuer 2020 ",
      von: "2019",
      bis: "2020-12-31",
      endungen: ["pdf", "docx"],
      ordner: "Dropbox/Steuer",
      nach_datum: true,
      max: 50,
      bereich: "name",
    });
  });

  it("zählt die gesetzten Kriterien, auch den Bereich (v0.1.8)", () => {
    expect(kriterienAnzahl(LEERER_FILTER)).toBe(0);
    expect(kriterienAnzahl({ ...LEERER_FILTER, text: "Rechnung", nachDatum: true })).toBe(0);
    expect(kriterienAnzahl({ ...LEERER_FILTER, von: "2019", bis: " ", endungen: ["pdf", "txt"] })).toBe(2);
    expect(kriterienAnzahl({ ...LEERER_FILTER, ordner: "A", bereich: "genau" })).toBe(2);
    expect(BEREICHE.map((b) => b.wert)).toEqual(["alles", "name", "genau"]);
  });
});
