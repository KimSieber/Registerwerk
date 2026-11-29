// Filter der Suche und die Anfrage daraus (v0.1.7, bis v0.1.6 in Suchfeld.tsx
// und Suche.tsx). Ohne React und mit Tests (Review M13-543620a0).

import type { Anfrage } from "../api";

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
}

export const LEERER_FILTER: SuchFilter = { text: "", von: "", bis: "", endungen: [], ordner: "", nachDatum: false };

/** true, wenn weder Suchwort noch Filter gesetzt sind. Die Sortierung zählt nicht. */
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
  };
}
