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
mod ueber;
mod vertrag;
mod zustand;

use registerwerk_core::anwendung::Belegung;
use registerwerk_core::Register;

use konfig::{konfig_laden, register_ordner};
use zustand::{DeltaStand, Leser, Pruefen};

fn main() {
    let vertrag = vertrag::builder();
    let builder = tauri::Builder::default();
    // Eigenes Menü nur unter macOS: „Über Registerwerk“ zeigt den Dialog der
    // Oberfläche (v0.1.9). Andere Systeme zeigen ohnehin kein Standardmenü.
    #[cfg(target_os = "macos")]
    let builder = builder.menu(ueber::menue).on_menu_event(|app, ereignis| {
        if ereignis.id() == ueber::MENUE_UEBER {
            use tauri::Emitter;
            let _ = app.emit(ueber::EREIGNIS_UEBER, ());
        }
    });
    builder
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
        .invoke_handler(vertrag.invoke_handler())
        .run(tauri::generate_context!())
        .expect("Registerwerk konnte nicht gestartet werden");
}
