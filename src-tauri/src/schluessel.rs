//! Befehle zum Schlüssel und zur Verschlüsselung des Registers (v0.1.0).

use registerwerk_core::{Fortschritt, UmstellErgebnis};
use registerwerk_core::anwendung::fehlermeldung::{Antwort, Fehlermeldung};
use registerwerk_core::anwendung::Belegung;
use registerwerk_core::verschluesselung::{self as vs, Schluessel};
use registerwerk_core::anwendung::kennzahlen::{self, SchluesselStand};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager};

use crate::konfig::{konfig_laden, register_ordner};
use crate::schluesselbund;
use crate::zustand::{blockierend, leser_zuruecksetzen, melder, vorgang};

/// Stand des Schlüssels für die Sperre beim Start und den Kasten im
/// Datenbank-Symbol (`anwendung::kennzahlen::schluessel_stand`).
#[tauri::command]
#[specta::specta]
pub(crate) async fn schluessel_stand(app: AppHandle) -> Antwort<SchluesselStand> {
    let (_, konfig) = konfig_laden(&app)?;
    let ordner = register_ordner(&app, &konfig)?;
    blockierend(move || kennzahlen::schluessel_stand(&ordner, schluesselbund::DAUERHAFT).map_err(Fehlermeldung::from)).await
}

/// Nimmt den Schlüssel des Registers entgegen (v0.1.0): prüft das Format,
/// bei einem verschlüsselten Register auch, ob er passt, legt ihn im
/// Schlüsselbund dieses Geräts ab und hinterlegt ihn im Kern.
#[tauri::command]
#[specta::specta]
pub(crate) async fn schluessel_eingeben(app: AppHandle, text: String) -> Antwort<()> {
    // Ändert keine Datei des Registers, darf also neben jedem Vorgang laufen
    let (_, konfig) = konfig_laden(&app)?;
    let ordner = register_ordner(&app, &konfig)?;
    blockierend(move || {
        let ergebnis = schluesselbund::SCHLUESSEL.eingeben(&ordner, &text);
        drop(text);
        leser_zuruecksetzen(&app);
        ergebnis.map_err(Fehlermeldung::from)
    })
    .await
}

/// Entfernt den Schlüssel von diesem Gerät: aus dem Schlüsselbund und aus
/// dem Arbeitsspeicher. Das Register selbst bleibt unverändert.
#[tauri::command]
#[specta::specta]
pub(crate) async fn schluessel_entfernen(app: AppHandle) -> Antwort<()> {
    let (_, konfig) = konfig_laden(&app)?;
    let ordner = register_ordner(&app, &konfig)?;
    blockierend(move || {
        app.state::<Belegung>().frei_nach_anhalten().map_err(Fehlermeldung::from)?;
        schluesselbund::SCHLUESSEL.entfernen(&ordner).map_err(Fehlermeldung::from)?;
        leser_zuruecksetzen(&app);
        Ok(())
    })
    .await
}

/// Verschlüsselt alle noch unverschlüsselten Dateien des Registers (v0.1.0).
/// `bestaetigung`: der Schlüssel ein zweites Mal, damit kein vertippter
/// Schlüssel das Register verschließt. Meldet den Fortschritt über `kanal`,
/// anhalten über `inhalte_abbrechen`, der nächste Aufruf macht weiter.
#[tauri::command]
#[specta::specta]
pub(crate) async fn register_verschluesseln(
    app: AppHandle,
    bestaetigung: String,
    kanal: Channel<Fortschritt>,
) -> Antwort<UmstellErgebnis> {
    let (_, konfig) = konfig_laden(&app)?;
    let ordner = register_ordner(&app, &konfig)?;
    let schluessel = Schluessel::aus_text(&bestaetigung).map_err(Fehlermeldung::from)?;
    drop(bestaetigung);
    if !vs::hinterlegt(&ordner) {
        return Err(registerwerk_core::Fehler::SchluesselFehlt.into());
    }
    if !vs::stimmt_ueberein(&ordner, &schluessel) {
        return Err(registerwerk_core::Fehler::BestaetigungFalsch.into());
    }
    drop(schluessel);
    // Arbeitskopien außerhalb des Cloud-Ordners, auf demselben Laufwerk
    let arbeit = app.path().app_cache_dir().ok().map(|o| o.join("verschluesseln"));
    let app2 = app.clone();
    // Die Prüfung nicht abwarten, sondern anhalten
    blockierend({
        let app = app.clone();
        move || {
            app.state::<Belegung>().pruefung_anhalten();
            Ok(())
        }
    })
    .await?;
    vorgang(&app, move |belegung| {
        // Die Suche hält Index und Scheiben zum Lesen offen
        leser_zuruecksetzen(&app2);
        vs::umstellen(&ordner, arbeit.as_deref(), belegung.abbrechen(), melder(kanal)).map_err(Fehlermeldung::from)
    })
    .await
}
