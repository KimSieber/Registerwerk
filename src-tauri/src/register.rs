//! Befehle zum Register als Ganzem: Angaben zur Anwendung, Stand und
//! Kennzahlen, Register wählen, Scheiben aufteilen.

use std::path::PathBuf;

use registerwerk_core::{AufteilErgebnis, Fortschritt, Konfiguration, Register, RegisterStand};
use registerwerk_core::anwendung::fehlermeldung::{Antwort, Fehlermeldung};
use registerwerk_core::anwendung::Belegung;
use registerwerk_core::anwendung::kennzahlen::{self, RegisterInfo};
use registerwerk_core::anwendung::register_wahl;
use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager};

use crate::konfig::{konfig_laden, umgebung_von, pdfium_ordner, regeln_laden, register_ordner, schluessel_laden, tessdata_ordner};
use crate::ordner::{RegelZeile, zeilen};
use crate::schluesselbund;
use crate::system::im_system;
use crate::zustand::{blockierend, leser_zuruecksetzen, melder, vorgang};

#[derive(Serialize, specta::Type)]
pub(crate) struct AstInfo {
    pub(crate) name: String,
    pub(crate) ort: String,
    pub(crate) fehlt: bool,
}

#[derive(Serialize, specta::Type)]
pub(crate) struct AppInfo {
    pub(crate) version: &'static str,
    /// Pfad der gefundenen Konfigurationsdatei.
    pub(crate) konfig_pfad: Option<String>,
    pub(crate) konfig_fehler: Option<String>,
    /// Name dieses Geräts.
    pub(crate) geraet: String,
    /// Äste dieses Geräts: Name, Ort, vorhanden.
    pub(crate) aeste: Vec<AstInfo>,
    /// Ordnerregeln aus `regeln.toml` im Register-Ordner.
    pub(crate) regeln: Vec<RegelZeile>,
    pub(crate) regeln_fehler: Option<String>,
    pub(crate) register_ordner: Option<String>,
    /// Ordner, aus dem PDFium geladen wird.
    pub(crate) pdfium_ordner: Option<String>,
    /// Ordner mit den Sprachdaten für die OCR.
    pub(crate) tessdata_ordner: Option<String>,
    /// Version der eingebauten Tesseract-Bibliothek.
    pub(crate) tesseract_version: String,
}

#[tauri::command]
#[specta::specta]
pub(crate) fn app_info(app: AppHandle) -> AppInfo {
    let mut info = AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        konfig_pfad: None,
        konfig_fehler: None,
        geraet: String::new(),
        aeste: Vec::new(),
        regeln: Vec::new(),
        regeln_fehler: None,
        register_ordner: None,
        pdfium_ordner: pdfium_ordner(&app).map(|p| p.display().to_string()),
        tessdata_ordner: tessdata_ordner(&app).map(|p| p.display().to_string()),
        tesseract_version: registerwerk_core::ocr_version(),
    };
    match konfig_laden(&app) {
        Ok((pfad, konfig)) => {
            info.konfig_pfad = Some(pfad.display().to_string());
            let ordner = register_ordner(&app, &konfig);
            match ordner.as_ref().map_err(|e| e.clone()).and_then(|o| regeln_laden(&konfig, o)) {
                Ok(regeln) => info.regeln = zeilen(&regeln),
                Err(fehler) => info.regeln_fehler = Some(fehler.meldung),
            }
            info.register_ordner = ordner.ok().map(|p| p.display().to_string());
            info.aeste = konfig
                .aeste
                .iter()
                .map(|(name, ort)| AstInfo { name: name.clone(), ort: ort.display().to_string(), fehlt: !ort.is_dir() })
                .collect();
            info.geraet = konfig.geraet;
        }
        Err(fehler) => info.konfig_fehler = Some(fehler.meldung),
    }
    info
}

/// Stand des Registers. `None`, solange noch kein Register angelegt ist.
#[tauri::command]
#[specta::specta]
pub(crate) async fn register_stand(app: AppHandle) -> Antwort<Option<RegisterStand>> {
    let (_, konfig) = konfig_laden(&app)?;
    let ordner = register_ordner(&app, &konfig)?;
    blockierend(move || {
        if !ordner.join(registerwerk_core::register::DATEINAME).is_file() {
            return Ok(None);
        }
        let register = Register::oeffnen_lesend(&ordner).map_err(Fehlermeldung::from)?;
        register.stand().map(Some).map_err(Fehlermeldung::from)
    }).await
}

/// Kennzahlen des Registers in `ordner` (`anwendung::kennzahlen`). Holt
/// vorher den Schlüssel für diesen Ordner aus dem Schlüsselbund.
pub(crate) fn register_info_von(konfig: &Konfiguration, ordner: &std::path::Path) -> Antwort<RegisterInfo> {
    schluessel_laden(ordner);
    kennzahlen::register_info(konfig, ordner, schluesselbund::DAUERHAFT).map_err(Fehlermeldung::from)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn register_info(app: AppHandle) -> Antwort<RegisterInfo> {
    let (_, konfig) = konfig_laden(&app)?;
    let ordner = register_ordner(&app, &konfig)?;
    blockierend(move || register_info_von(&konfig, &ordner)).await
}

/// Wählt einen anderen Ordner für das Register, etwa nachdem es verschoben
/// wurde. Liegt dort noch keines, geschieht ohne `bestaetigt` nichts: Die
/// Oberfläche fragt erst nach, ob dort ein neues, leeres entstehen soll.
/// Liefert die Kennzahlen des Ordners und ob er jetzt gilt.
#[tauri::command]
#[specta::specta]
pub(crate) async fn register_waehlen(app: AppHandle, ordner: String, bestaetigt: bool) -> Antwort<(RegisterInfo, bool)> {
    blockierend(move || {
        // Die Prüfung beim Start gilt dem bisherigen Register
        app.state::<Belegung>().frei_nach_anhalten().map_err(Fehlermeldung::from)?;
        let ergebnis = register_wahl::register_waehlen(
            &umgebung_von(&app),
            &PathBuf::from(ordner),
            bestaetigt,
            schluesselbund::DAUERHAFT,
        )
        .map_err(Fehlermeldung::from)?;
        leser_zuruecksetzen(&app);
        Ok(ergebnis)
    })
    .await
}

/// Zeigt den Ordner des Registers im Finder bzw. Dateimanager.
#[tauri::command]
#[specta::specta]
pub(crate) async fn register_im_finder(app: AppHandle) -> Antwort<()> {
    let (_, konfig) = konfig_laden(&app)?;
    let ordner = register_ordner(&app, &konfig)?;
    blockierend(move || im_system(&ordner, true)).await
}

/// Teilt Scheiben, die über der Grenze liegen, in kleinere (v0.0.8). Meldet
/// den Fortschritt über `kanal`. Anhalten über `inhalte_abbrechen`, der
/// nächste Aufruf macht weiter.
#[tauri::command]
#[specta::specta]
pub(crate) async fn scheiben_aufteilen(app: AppHandle, kanal: Channel<Fortschritt>) -> Antwort<AufteilErgebnis> {
    let (_, konfig) = konfig_laden(&app)?;
    let ordner = register_ordner(&app, &konfig)?;
    let app2 = app.clone();
    vorgang(&app, move |belegung| {
        // Die Suche hält die Scheiben zum Lesen offen
        leser_zuruecksetzen(&app2);
        let mut register = Register::oeffnen(&ordner).map_err(Fehlermeldung::from)?;
        register.scheiben_aufteilen(melder(kanal), belegung.abbrechen()).map_err(Fehlermeldung::from)
    })
    .await
}
