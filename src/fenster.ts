// Größen schwebender Felder im Fenster (v0.1.8).
//
// Das Feld des Datenbank-Symbols lief bei kleinem Fenster unten heraus, die
// Knöpfe darunter waren nicht erreichbar (Kim, 29.11.2026). Es bekommt
// deshalb höchstens die Höhe bis zum unteren Fensterrand und scrollt darin.

/** Abstand zum unteren Fensterrand */
export const RAND = 12;
/** Kleiner wird das Feld nicht, auch wenn das Fenster sehr niedrig ist */
export const MINDESTENS = 160;

/** Höchste Höhe eines Feldes, dessen Oberkante `oben` Pixel unter dem Fensterrand liegt. */
export function feldhoehe(fensterhoehe: number, oben: number): number {
  return Math.max(MINDESTENS, Math.floor(fensterhoehe - oben - RAND));
}
