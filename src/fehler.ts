// Fehler aus dem Rust-Teil (v0.1.7, Review A6-79373daf).
//
// Jeder Befehl meldet einen Fehler als { code, meldung }. Der Code ist der
// Name der Variante von `Fehler` im Kern, etwa „VorgangLaeuft“, oder
// „Allgemein“ für Fehler ohne eigene Variante. Entschieden wird nach dem
// Code, nie nach dem Text. Bis v0.1.6 kam nur Text. Die Typen erzeugt
// tauri-specta aus dem Kern (bindungen.ts).

import type { Fehlercode, Fehlermeldung } from "./bindungen";

export type { Fehlercode, Fehlermeldung };

function istFehlermeldung(e: unknown): e is Fehlermeldung {
  return (
    typeof e === "object" &&
    e !== null &&
    typeof (e as Fehlermeldung).code === "string" &&
    typeof (e as Fehlermeldung).meldung === "string"
  );
}

/** Text eines Fehlers für die Anzeige, gleich woher er kommt */
export function fehlertext(e: unknown): string {
  if (istFehlermeldung(e)) return e.meldung;
  if (e instanceof Error) return e.message;
  return String(e);
}

/** Code eines Fehlers aus dem Rust-Teil, sonst null */
export function fehlercode(e: unknown): Fehlercode | null {
  return istFehlermeldung(e) ? e.code : null;
}
