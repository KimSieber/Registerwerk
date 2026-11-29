// Schnittstelle zum Rust-Teil (v0.1.7).
//
// Typen, Befehle und Konstanten entstehen aus Rust in `bindungen.ts`
// (src-tauri/src/vertrag.rs, erzeugt von `npm test`). Bis v0.1.6 standen sie
// hier ein zweites Mal von Hand. Hier bleibt nur, was es in Rust nicht gibt:
// Aufrufe mit Fortschritt über einen Kanal, die Adresse der Vorschauen und
// die Meldung „geändert“ zwischen den Ansichten.
import { Channel } from "@tauri-apps/api/core";
import { commands, type Fortschritt, type Meldung } from "./bindungen";

export * from "./bindungen";

/** Ruft einen Befehl mit Kanal auf und reicht jede Meldung an `bei` weiter. */
function mitKanal<M, T>(bei: (m: M) => void, aufruf: (kanal: Channel<M>) => Promise<T>): Promise<T> {
  const kanal = new Channel<M>();
  kanal.onmessage = bei;
  return aufruf(kanal);
}

export const registerVerschluesseln = (bestaetigung: string, beiFortschritt: (f: Fortschritt) => void) =>
  mitKanal(beiFortschritt, (k) => commands.registerVerschluesseln(bestaetigung, k));

export const scheibenAufteilen = (beiFortschritt: (f: Fortschritt) => void) =>
  mitKanal(beiFortschritt, (k) => commands.scheibenAufteilen(k));

export const inhalteLesen = (beiFortschritt: (f: Fortschritt) => void) =>
  mitKanal(beiFortschritt, (k) => commands.inhalteLesen(k));

export const vorschauenErzeugen = (beiFortschritt: (f: Fortschritt) => void) =>
  mitKanal(beiFortschritt, (k) => commands.vorschauenErzeugen(k));

export const ocrAusfuehren = (beiFortschritt: (f: Fortschritt) => void) =>
  mitKanal(beiFortschritt, (k) => commands.ocrAusfuehren(k));

export const textebeneSchreiben = (probelauf: boolean, eine: boolean, beiFortschritt: (f: Fortschritt) => void) =>
  mitKanal(beiFortschritt, (k) => commands.textebeneSchreiben(probelauf, eine, k));

export const sucheAufbauen = (beiFortschritt: (f: Fortschritt) => void) =>
  mitKanal(beiFortschritt, (k) => commands.sucheAufbauen(k));

export const verarbeiten = (
  ausgeschlossen: string[],
  ohneOnline: boolean,
  entfernen: boolean,
  beiMeldung: (m: Meldung) => void,
) => mitKanal(beiMeldung, (k) => commands.verarbeiten(ausgeschlossen, ohneOnline, entfernen, k));

/** Adresse einer Vorschau über das Protokoll `vorschau://` der Hülle */
export const vorschauUrl = (datei: number, seite: number) =>
  (navigator.userAgent.includes("Windows") ? "http://vorschau.localhost" : "vorschau://localhost") +
  `/${datei}/${seite}`;

/** Meldet allen Ansichten, dass sich Register oder Regeln geändert haben. */
export const GEAENDERT = "registerwerk:geaendert";
export const geaendertMelden = () => window.dispatchEvent(new Event(GEAENDERT));
