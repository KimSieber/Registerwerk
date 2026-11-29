// Tests der Fehler aus dem Rust-Teil (v0.1.7)
import { describe, expect, it } from "vitest";
import { fehlercode, fehlertext } from "./fehler";

describe("Fehler", () => {
  const vomKern = { code: "VorgangLaeuft", meldung: "Es läuft bereits ein Vorgang." };

  it("Fehler des Kerns: Text und Code", () => {
    expect(fehlertext(vomKern)).toBe("Es läuft bereits ein Vorgang.");
    expect(fehlercode(vomKern)).toBe("VorgangLaeuft");
  });

  it("andere Fehler: Text ohne Code", () => {
    expect(fehlertext(new Error("Netz weg"))).toBe("Netz weg");
    expect(fehlertext("nur Text")).toBe("nur Text");
    expect(fehlertext(null)).toBe("null");
    expect(fehlercode(new Error("x"))).toBeNull();
    expect(fehlercode("VorgangLaeuft")).toBeNull();
    expect(fehlercode(null)).toBeNull();
  });

  it("ein Objekt ohne beide Felder ist keine Fehlermeldung", () => {
    expect(fehlercode({ code: "X" })).toBeNull();
    expect(fehlercode({ code: 1, meldung: "x" })).toBeNull();
    expect(fehlertext({ meldung: "x" })).toBe("[object Object]");
  });
});
