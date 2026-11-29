// Unter Windows kein zusätzliches Konsolenfenster in der Release-Fassung.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Tauri-Hülle um den Kern. Enthält keine Fachlogik, nur die Befehle für die
//! Oberfläche und die Suche nach Konfiguration und Register-Ordner.

mod delta;
mod konfig;
mod ordner;
mod register;
mod schluessel;
mod schluesselbund;
mod schritte;
mod suche;
mod system;
mod zustand;

use registerwerk_core::anwendung::Belegung;
use registerwerk_core::Register;

use konfig::{konfig_laden, register_ordner};
use zustand::{DeltaStand, Leser, Pruefen};

fn main() {
    tauri::Builder::default()
        .manage(Belegung::default())
        .manage(Leser::default())
        .manage(Pruefen::default())
        .manage(DeltaStand::default())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // Vor dem ersten Zugriff der Oberfläche: Register aus v0.0.8 auf das
            // klassische Journal umstellen. Danach ändert Lesen keine Datei (v0.0.9).
            let handle = app.handle();
            if let Ok((_, konfig)) = konfig_laden(handle) {
                if let Ok(ordner) = register_ordner(handle, &konfig) {
                    match Register::journal_vorbereiten(&ordner) {
                        Ok(true) => {}
                        Ok(false) => eprintln!("Register: Journal noch nicht umgestellt, das Register ist in Gebrauch."),
                        Err(f) => eprintln!("Register: Journal nicht umgestellt: {f}"),
                    }
                }
            }
            Ok(())
        })
        .register_asynchronous_uri_scheme_protocol("vorschau", |ctx, anfrage, antwort| {
            suche::vorschau_protokoll(ctx.app_handle().clone(), anfrage, antwort)
        })
        .invoke_handler(tauri::generate_handler![
            register::app_info,
            register::register_stand,
            delta::dateibaum_einlesen,
            delta::delta_pruefen,
            delta::delta_dateien,
            delta::delta_liste,
            delta::verarbeiten,
            delta::laden_ueberspringen,
            ordner::regeln_lesen,
            ordner::regeln_speichern,
            ordner::ordner_liste,
            ordner::ordner_pruefen,
            ordner::ordner_pruefen_abbrechen,
            ordner::nur_online_ordner,
            ordner::ordner_im_finder,
            register::register_info,
            register::register_waehlen,
            register::scheiben_aufteilen,
            schluessel::schluessel_stand,
            schluessel::schluessel_eingeben,
            schluessel::schluessel_entfernen,
            delta::pruefung_anhalten,
            schluessel::register_verschluesseln,
            register::register_im_finder,
            ordner::ordner_waehlen,
            ordner::ast_hinzufuegen,
            ordner::ast_loesen,
            ordner::ordner_entfernen,
            schritte::inhalte_lesen,
            schritte::inhalte_abbrechen,
            schritte::vorschauen_erzeugen,
            schritte::ocr_ausfuehren,
            schritte::textebene_schreiben,
            suche::dateien_mit_vorschau,
            suche::seitentexte,
            schritte::suche_aufbauen,
            suche::suchen,
            suche::suche_angaben,
            suche::datei_details,
            suche::original_oeffnen,
            suche::im_finder_zeigen
        ])
        .run(tauri::generate_context!())
        .expect("Registerwerk konnte nicht gestartet werden");
}
