// Tests der Oberfläche (v0.1.7): Vitest lädt den Code über dieselbe
// Umwandlung wie der Bau der App (vite.config.ts).
//
// Getestet werden die reinen Funktionen ohne React. Für sie gilt dieselbe
// Grenze wie in Rust: 90 % der Zeilen und Funktionen je Datei. Geprüft wird
// sie an einer Stelle für beide, in scripts/auswertung.mjs (`npm run pruefen`),
// deshalb hier keine eigene. Komponenten mit simuliertem Browser folgen in
// v0.2.x.
import { defineConfig, mergeConfig } from "vitest/config";
import vite from "./vite.config";

/** Dateien mit Logik, deren Abdeckung gemessen wird */
export const LOGIK = [
  "src/fehler.ts",
  "src/fenster.ts",
  "src/schluesselstand.ts",
  "src/ordner/stufen.ts",
  "src/register/auswahl.ts",
  "src/suche/filter.ts",
];

export default mergeConfig(
  vite,
  defineConfig({
    test: {
      include: ["src/**/*.test.ts"],
      environment: "node",
      coverage: {
        provider: "v8",
        include: LOGIK,
        reporter: ["text", "json-summary"],
        reportsDirectory: "target/pruefen/oberflaeche",
      },
    },
  }),
);
