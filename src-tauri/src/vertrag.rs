//! Vertrag zwischen Rust und Oberfläche (v0.1.7, Review A6-5d232aab).
//!
//! Alle Befehle stehen hier genau einmal. Daraus entstehen der Aufruf in
//! Tauri und die Datei `src/bindungen.ts` mit Typen, Befehlen, Parametern
//! und Fehlern. Bis v0.1.6 pflegte `src/api.ts` das alles von Hand ein
//! zweites Mal.
//!
//! Erzeugt wird die Datei nur im Test `bindungen_sind_aktuell`, nie zur
//! Laufzeit: Das gebaute Programm schreibt nichts in den Projektordner
//! (Grundsatz 7).

use registerwerk_core::ablauf;
use tauri_specta::{collect_commands, Builder};

use crate::{delta, ordner, register, schluessel, schritte, suche, ueber};

/// Befehle der Oberfläche, alphabetisch.
pub(crate) fn builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new()
        // Zahlen sind Zähler und Bytes, weit unter 2^53: als `number` wie bisher
        .dangerously_cast_bigints_to_number()
        // Eine Form je Typ: Die Strukturen gehen fast alle nur in eine
        // Richtung, getrennte Formen für Senden und Empfangen wären nur Lärm
        .disable_serde_phases()
        // Bits der anstehenden Schritte im Delta (registerwerk_core::ablauf)
        .constant("SCHRITT_INHALT", ablauf::INHALT)
        .constant("SCHRITT_VORSCHAU", ablauf::VORSCHAU)
        .constant("SCHRITT_OCR", ablauf::OCR)
        .constant("SCHRITT_TEXTEBENE", ablauf::TEXTEBENE)
        // Ereignis aus dem Menü von macOS: Dialog „Über Registerwerk“ zeigen
        .constant("EREIGNIS_UEBER", ueber::EREIGNIS_UEBER)
        .commands(collect_commands![
        delta::dateibaum_einlesen,
        delta::delta_dateien,
        delta::delta_liste,
        delta::delta_pruefen,
        delta::laden_ueberspringen,
        delta::pruefung_anhalten,
        delta::verarbeiten,
        ordner::ast_hinzufuegen,
        ordner::ast_loesen,
        ordner::nur_online_ordner,
        ordner::ordner_entfernen,
        ordner::ordner_im_finder,
        ordner::ordner_liste,
        ordner::ordner_pruefen,
        ordner::ordner_pruefen_abbrechen,
        ordner::ordner_waehlen,
        ordner::regeln_lesen,
        ordner::regeln_speichern,
        register::app_info,
        register::register_im_finder,
        register::register_info,
        register::register_stand,
        register::register_waehlen,
        register::scheiben_aufteilen,
        schluessel::register_verschluesseln,
        schluessel::schluessel_eingeben,
        schluessel::schluessel_entfernen,
        schluessel::schluessel_stand,
        schritte::inhalte_abbrechen,
        schritte::inhalte_lesen,
        schritte::ocr_ausfuehren,
        schritte::suche_aufbauen,
        schritte::textebene_schreiben,
        schritte::vorschauen_erzeugen,
        suche::datei_details,
        suche::dateien_mit_vorschau,
        suche::im_finder_zeigen,
        suche::original_oeffnen,
        suche::seitentexte,
        suche::suche_angaben,
        suche::suchen,
        ueber::ueber_info,
        ueber::ueber_oeffnen,
        ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// Ort der erzeugten Datei im Projekt.
    fn ziel() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/bindungen.ts")
    }

    fn erzeugen(pfad: &Path) {
        let ts = specta_typescript::Typescript::default()
            .header("// Erzeugt aus Rust (src-tauri/src/vertrag.rs) von `npm test`. Nicht von Hand ändern.");
        builder().export(ts, pfad).expect("bindungen.ts erzeugen");
    }

    /// Erzeugt die Bindungen neu und vergleicht sie mit `src/bindungen.ts`.
    /// Weichen sie ab, wird die Datei ersetzt und der Test scheitert: Die
    /// Änderung am Vertrag soll bewusst geprüft und mit committet werden.
    #[test]
    fn bindungen_sind_aktuell() {
        let tmp = std::env::temp_dir().join(format!("registerwerk-bindungen-{}.ts", std::process::id()));
        erzeugen(&tmp);
        let neu = std::fs::read_to_string(&tmp).unwrap();
        let _ = std::fs::remove_file(&tmp);
        let alt = std::fs::read_to_string(ziel()).unwrap_or_default();
        if alt != neu {
            std::fs::write(ziel(), &neu).unwrap();
            panic!("src/bindungen.ts war nicht aktuell und wurde neu erzeugt. Bitte prüfen und erneut testen.");
        }
    }
}
