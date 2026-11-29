// Tests der Ordnerregeln (Review M13-e8b1f2d0): Vererbung und `setzen`
// entscheiden, was gelesen und was aus dem Register entfernt wird.
import { describe, expect, it } from "vitest";
import type { Stufe } from "../api";
import {
  alsZeilen,
  ausZeilen,
  ERKLAERUNG,
  geerbt,
  gleich,
  hatRegelnUnter,
  NAMEN,
  oberordner,
  setzen,
  wirksam,
} from "./stufen";

const regeln = (eintraege: [string, Stufe][]) => new Map<string, Stufe>(eintraege);

describe("Ordnerregeln", () => {
  const r = regeln([
    ["Dropbox", "voll"],
    ["Dropbox/Musik", "metadaten"],
    ["Dropbox/Musik/Hörbücher", "ausgeschlossen"],
  ]);

  it("erbt von dem nächsten Oberordner mit Regel", () => {
    expect(geerbt(r, "Dropbox/Archiv/2020")).toEqual({ stufe: "voll", von: "Dropbox" });
    expect(geerbt(r, "Dropbox/Musik/Rock")).toEqual({ stufe: "metadaten", von: "Dropbox/Musik" });
    expect(geerbt(r, "Dropbox/Musik/Hörbücher/Krimi")).toEqual({ stufe: "ausgeschlossen", von: "Dropbox/Musik/Hörbücher" });
    // Die eigene Regel zählt nicht als geerbt
    expect(geerbt(r, "Dropbox/Musik")).toEqual({ stufe: "voll", von: "Dropbox" });
    expect(geerbt(r, "Dropbox")).toBeNull();
    expect(geerbt(r, "Dokumente/Briefe")).toBeNull();
  });

  it("wirksam: eigene Regel vor geerbter, ohne Regel „Aus“", () => {
    expect(wirksam(r, "Dropbox/Musik")).toEqual({ stufe: "metadaten", eigene: true, von: "Dropbox/Musik" });
    expect(wirksam(r, "Dropbox/Musik/Rock")).toEqual({ stufe: "metadaten", eigene: false, von: "Dropbox/Musik" });
    expect(wirksam(r, "Dokumente")).toEqual({ stufe: "ausgeschlossen", eigene: false, von: null });
  });

  it("ein Name mit gleichem Anfang ist kein Unterordner", () => {
    expect(geerbt(r, "Dropbox2/x")).toBeNull();
    expect(wirksam(r, "Dropbox/Musiker").von).toBe("Dropbox");
  });

  it("setzen legt nur Regeln an, die etwas ändern", () => {
    // Gleich der geerbten: keine eigene Regel
    expect([...setzen(r, "Dropbox/Archiv", "voll")]).toEqual([...r]);
    // Abweichend: eigene Regel
    expect(setzen(r, "Dropbox/Archiv", "metadaten").get("Dropbox/Archiv")).toBe("metadaten");
    // „Aus“ ohne geerbte Regel: nichts anzulegen
    expect(setzen(r, "Dokumente", "ausgeschlossen").has("Dokumente")).toBe(false);
    expect(setzen(r, "Dokumente", "voll").get("Dokumente")).toBe("voll");
  });

  it("setzen auf die geerbte Stufe entfernt die eigene Regel", () => {
    const neu = setzen(r, "Dropbox/Musik", "voll");
    expect(neu.has("Dropbox/Musik")).toBe(false);
    // Die Regel darunter bleibt und erbt jetzt von Dropbox
    expect(neu.get("Dropbox/Musik/Hörbücher")).toBe("ausgeschlossen");
    expect(wirksam(neu, "Dropbox/Musik/Rock").stufe).toBe("voll");
  });

  it("setzen ändert die übergebenen Regeln nicht", () => {
    const vorher = [...r];
    setzen(r, "Dropbox/Archiv", "ausgeschlossen");
    expect([...r]).toEqual(vorher);
  });

  it("Regeln unter einem Ordner", () => {
    expect(hatRegelnUnter(r, "Dropbox")).toBe(true);
    expect(hatRegelnUnter(r, "Dropbox/Musik/Hörbücher")).toBe(false);
    expect(hatRegelnUnter(regeln([["Dropbox2", "voll"]]), "Dropbox")).toBe(false);
  });

  it("Zeilen hin und zurück, sortiert nach Ordner", () => {
    const zeilen = alsZeilen(r);
    expect(zeilen.map((z) => z.ordner)).toEqual(["Dropbox", "Dropbox/Musik", "Dropbox/Musik/Hörbücher"]);
    expect(gleich(ausZeilen(zeilen), r)).toBe(true);
  });

  it("gleich vergleicht Größe und Stufen", () => {
    expect(gleich(r, new Map(r))).toBe(true);
    expect(gleich(r, setzen(r, "Dropbox/Archiv", "metadaten"))).toBe(false);
    expect(gleich(regeln([["a", "voll"]]), regeln([["a", "metadaten"]]))).toBe(false);
  });

  it("Oberordner vom obersten an", () => {
    expect(oberordner("Dropbox/Musik/Rock")).toEqual(["Dropbox", "Dropbox/Musik"]);
    expect(oberordner("Dropbox")).toEqual([]);
  });

  it("Namen und Erklärungen für jede Stufe", () => {
    for (const s of ["voll", "metadaten", "ausgeschlossen"] as Stufe[]) {
      expect(NAMEN[s]).toBeTruthy();
      expect(ERKLAERUNG[s]).toBeTruthy();
    }
  });
});
