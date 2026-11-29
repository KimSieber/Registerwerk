// Filter der Suche und die Anfrage daraus (v0.1.7, bis v0.1.6 in Suchfeld.tsx
// und Suche.tsx). Ohne React und mit Tests (Review M13-543620a0).

import type { Anfrage, Bereich } from "../api";

/** Höchstzahl der Treffer, die die Liste zeigt. */
export const MAX = 2000;

/** Was im Suchfeld und in den Kriterien eingestellt ist. */
export interface SuchFilter {
  text: string;
  von: string;
  bis: string;
  endungen: string[];
  ordner: string;
  nachDatum: boolean;
  /** Wo gesucht wird: überall, nur im Dateinamen oder nach dem genauen Dateinamen (v0.1.8) */
  bereich: Bereich;
}

export const LEERER_FILTER: SuchFilter = {
  text: "",
  von: "",
  bis: "",
  endungen: [],
  ordner: "",
  nachDatum: false,
  bereich: "alles",
};

/** Auswahl „Suchen in“ der Kriterien (v0.1.8) */
export const BEREICHE: { wert: Bereich; name: string; hinweis: string }[] = [
  { wert: "alles", name: "Name und Inhalt", hinweis: "Dateiname, Ordner und Text" },
  { wert: "name", name: "Nur Dateiname", hinweis: "Jedes Suchwort im Dateinamen, auch als Teil" },
  {
    wert: "genau",
    name: "Genauer Dateiname",
    hinweis: "Der ganze Name, mit oder ohne Endung. Groß- und Kleinschreibung zählen nicht",
  },
];

/** Zahl der gesetzten Kriterien für den Knopf „Kriterien“. Suchwort und Sortierung zählen nicht. */
export function kriterienAnzahl(f: SuchFilter): number {
  return (
    [f.von, f.bis, f.ordner].filter((s) => s.trim()).length +
    (f.endungen.length ? 1 : 0) +
    (f.bereich !== "alles" ? 1 : 0)
  );
}

/**
 * true, wenn weder Suchwort noch Filter gesetzt sind. Sortierung und Bereich zählen nicht: Ohne
 * Suchwort grenzt der Bereich nichts ein.
 */
export function istLeer(f: SuchFilter) {
  return !f.text.trim() && !f.von.trim() && !f.bis.trim() && f.endungen.length === 0 && !f.ordner;
}

/**
 * Die Anfrage an den Kern. Leere Datumsfelder und kein Ordner werden `null`, Leerraum um die
 * Daten fällt weg. Das Suchwort geht unverändert hinaus, der Kern zerlegt es selbst.
 */
export function anfrageAus(f: SuchFilter, max = MAX): Anfrage {
  return {
    text: f.text,
    von: f.von.trim() || null,
    bis: f.bis.trim() || null,
    endungen: f.endungen,
    ordner: f.ordner || null,
    nach_datum: f.nachDatum,
    max,
    bereich: f.bereich,
  };
}
