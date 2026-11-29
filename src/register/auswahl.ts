// Auswahl im Delta-Lauf (v0.1.7, bis v0.1.6 in Ablauf.tsx).
//
// Was hier gerechnet wird, geht an `verarbeiten` und entscheidet, was
// aufgenommen, geladen und aus dem Register entfernt wird. Deshalb ohne React
// und mit Tests (Review M13-905ee34c).
//
// `aus` enthält abgewählte Ordner und Dateien. Die Einträge überschneiden
// sich nie: Wird ein Ordner abgewählt, gehen abgewählte Einträge darunter in
// ihm auf.

import type { DeltaAntwort, DeltaDatei, OrdnerZahl } from "../api";
import { alsDauer, alsZahl } from "../format";

/** Ab so vielen zu entfernenden Einträgen fragt die Oberfläche einmal nach (v0.1.1). */
export const ENTFERNEN_FRAGEN_AB = 100;

/** Was gewählt ist: Dateien zum Verarbeiten, davon „nur online“, und zu Entfernendes. */
export interface Gewaehlt {
  dateien: number;
  online: number;
  entfernen: number;
}

/** Schalter für den Lauf */
export interface Schalter {
  /** „nur online“-Dateien diesmal auslassen */
  ohneOnline: boolean;
  /** „Diesmal behalten“: nichts entfernen */
  ohneEntfernen: boolean;
}

/** Wählt `pfad` ab oder wieder an. Beim Abwählen gehen Einträge darunter im Ordner auf. */
export function umschalten(aus: ReadonlySet<string>, pfad: string): Set<string> {
  const n = new Set(aus);
  if (n.has(pfad)) {
    n.delete(pfad);
  } else {
    for (const p of [...n]) if (p.startsWith(pfad + "/")) n.delete(p);
    n.add(pfad);
  }
  return n;
}

/**
 * Zählt, was gewählt ist: alles außer dem Abgewählten. Abgewählte Ordner zählen mit ihrem Bestand
 * aus `ordner`, einzelne Dateien mit ihren Angaben aus `dateien` (dem, was die Oberfläche schon
 * kennt). Unbekannte Dateien zählen als eine Datei, die nicht nur online ist.
 */
export function gewaehlt(
  delta: DeltaAntwort | null,
  ordner: ReadonlyMap<string, OrdnerZahl>,
  dateien: ReadonlyMap<string, DeltaDatei>,
  aus: ReadonlySet<string>,
  { ohneOnline, ohneEntfernen }: Schalter,
): Gewaehlt {
  if (!delta) return { dateien: 0, online: 0, entfernen: 0 };
  let n = delta.uebersicht.dateien;
  let online = delta.uebersicht.nur_online;
  let entfernen = delta.lauf.entfernt + delta.lauf.reduziert;
  for (const p of aus) {
    const o = ordner.get(p);
    if (o) {
      n -= o.dateien;
      online -= o.nur_online;
      entfernen -= o.entfernen;
    } else {
      const d = dateien.get(p);
      n -= 1;
      online -= d?.nur_online ? 1 : 0;
      entfernen -= d?.art === "entfernen" ? 1 : 0;
    }
  }
  if (ohneOnline) {
    n -= online;
    online = 0;
  }
  if (ohneEntfernen) entfernen = 0;
  return { dateien: n, online, entfernen };
}

/** Vor dem Verarbeiten einmal nachfragen? */
export const nachfragen = (g: Gewaehlt) => g.entfernen > ENTFERNEN_FRAGEN_AB;

/** Etwas zu tun: Dateien, Dateien nur mit Namen (kommen immer mit) oder zu Entfernendes. */
export const etwasGewaehlt = (g: Gewaehlt, nurNamen: number) => g.dateien > 0 || nurNamen > 0 || g.entfernen > 0;

/** Wie der Haken eines Ordners im Baum aussieht. */
export interface Haken {
  /** Ordner nur mit Dateien nur mit Namen: fester grauer Haken (v0.1.1) */
  nurName: boolean;
  an: boolean;
  /** Teilweise gewählt */
  teils: boolean;
  /** Nicht umschaltbar: ein Oberordner ist abgewählt, oder es gibt nichts zu wählen */
  gesperrt: boolean;
}

/**
 * Zustand des Hakens eines Ordners. Ohne „nur online“ fallen diese Dateien weg, mit „Diesmal
 * behalten“ das zu Entfernende (v0.1.3). Bleibt nichts zu wählen, ist der Ordner nicht angehakt,
 * sonst mit einem der Schalter oder abgewählten Einträgen darunter nur zum Teil.
 */
export function haken(o: OrdnerZahl, aus: ReadonlySet<string>, vorfahrAus: boolean, s: Schalter): Haken {
  const nurName = o.dateien === 0 && o.entfernen === 0;
  const gewaehlt = !vorfahrAus && !aus.has(o.pfad);
  const wahlbar = (s.ohneOnline ? o.dateien - o.nur_online : o.dateien) + (s.ohneEntfernen ? 0 : o.entfernen);
  const nichtsWahlbar = wahlbar === 0;
  const teils =
    gewaehlt &&
    !nichtsWahlbar &&
    ([...aus].some((p) => p.startsWith(o.pfad + "/")) ||
      (s.ohneOnline && o.nur_online > 0) ||
      (s.ohneEntfernen && o.entfernen > 0));
  return { nurName, an: gewaehlt && !nichtsWahlbar, teils, gesperrt: vorfahrAus || nichtsWahlbar };
}

/**
 * Dauer einer Prüfung, aufgeteilt in Dateibaum und Abgleich im Register (v0.1.8). So ist zu
 * sehen, wo die Zeit hingeht.
 */
export function pruefdauer(lauf: { dauer_ms: number; dateibaum_ms: number }): string {
  return `in ${alsDauer(lauf.dateibaum_ms + lauf.dauer_ms)} (Dateibaum ${alsDauer(lauf.dateibaum_ms)}, Register ${alsDauer(lauf.dauer_ms)})`;
}

/**
 * Hinweis nach „Verarbeiten“ zur Grundlage des Laufs (v0.1.8): Verarbeitet wird, was die Prüfung
 * gezeigt hat. Was sich seither geändert hat, bleibt unberührt. Galt die Prüfung nicht mehr, wurde
 * der Dateibaum neu gelesen. Ohne Besonderheit: null.
 */
export function grundlage(e: { mit_pruefung: boolean; unberuehrt: number; abgebrochen: boolean }): string | null {
  if (!e.mit_pruefung) {
    return e.abgebrochen ? null : "Der Dateibaum wurde neu gelesen, weil sich seit der Prüfung etwas geändert hatte.";
  }
  if (e.unberuehrt === 0) return null;
  const n = e.unberuehrt === 1 ? "Eine Datei hat" : `${alsZahl(e.unberuehrt)} Dateien haben`;
  return `${n} sich seit der Prüfung verändert und ${e.unberuehrt === 1 ? "blieb" : "blieben"} diesmal unberührt. Die nächste Prüfung zeigt sie wieder.`;
}
