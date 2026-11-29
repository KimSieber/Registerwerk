// Stand der Verschlüsselung für die Oberfläche (v0.1.7, bis v0.1.6 in
// Verschluesselung.tsx). Ohne React und mit Tests (Review M13-b355091f).

import type { Fortschritt, UmstellErgebnis, VerschluesselungStand } from "./api";

/** Länge eines Schlüssels in Hex-Zeichen (256 Bit). */
export const SCHLUESSEL_ZEICHEN = 64;

/** Zählt die Zeichen einer Eingabe. Leerraum und Bindestriche zählen nicht, wie im Kern. */
export const zeichen = (text: string) => text.replace(/[\s-]/g, "").length;

/** Hat die Eingabe die Länge eines Schlüssels? Ob es Hex-Zeichen sind, prüft der Kern. */
export const vollstaendig = (text: string) => zeichen(text) === SCHLUESSEL_ZEICHEN;

/** Was der Kasten „Verschlüsselung“ zeigt. */
export interface Anzeige {
  /** Noch unverschlüsselte Dateien */
  offen: number;
  /** Alles verschlüsselt */
  fertig: boolean;
  marke: "verschlüsselt" | "teilweise" | "unverschlüsselt";
  /** Schritt der Umstellung: 1 Schlüssel speichern, 2 bestätigen und verschlüsseln, null nichts zu tun */
  schritt: 1 | 2 | null;
  /** Knopf in Schritt 2 */
  knopf: "Register verschlüsseln" | "Verschlüsseln fortsetzen";
}

/**
 * Anzeige aus dem Stand. Nach einem vollständigen Lauf ist nichts mehr offen, auch bevor der neue
 * Stand da ist. Ein angehaltener Lauf oder schon verschlüsselte Dateien heißen „fortsetzen“.
 */
export function anzeige(v: VerschluesselungStand, ergebnis: UmstellErgebnis | null): Anzeige {
  const offen = ergebnis && !ergebnis.abgebrochen ? 0 : v.unverschluesselt;
  const fertig = v.dateien > 0 && offen === 0;
  const marke = fertig ? "verschlüsselt" : v.verschluesselt > 0 ? "teilweise" : "unverschlüsselt";
  const schritt = offen === 0 ? null : v.schluessel_hinterlegt ? 2 : 1;
  const knopf = ergebnis?.abgebrochen || v.verschluesselt > 0 ? "Verschlüsseln fortsetzen" : "Register verschlüsseln";
  return { offen, fertig, marke, schritt, knopf };
}

/** Nummer der Datei, an der die Umstellung gerade arbeitet, höchstens die letzte. */
export const aktuelleDatei = (f: Fortschritt) => Math.min(f.erledigt + 1, f.gesamt);

/** Fortschritt in Prozent für den Balken, 0 ohne Angabe. */
export const prozent = (f: Fortschritt | null) => (f && f.gesamt > 0 ? (f.erledigt / f.gesamt) * 100 : 0);
