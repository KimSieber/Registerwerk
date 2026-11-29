// Höhe schwebender Felder (v0.1.8)
import { describe, expect, it } from "vitest";
import { MINDESTENS, RAND, feldhoehe } from "./fenster";

describe("feldhoehe", () => {
  it("reicht bis kurz vor den unteren Fensterrand", () => {
    expect(feldhoehe(800, 70)).toBe(800 - 70 - RAND);
    expect(feldhoehe(800.6, 70.2)).toBe(718);
  });

  it("wird nie kleiner als das Mindestmaß", () => {
    expect(feldhoehe(200, 70)).toBe(MINDESTENS);
  });
});
