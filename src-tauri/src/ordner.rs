//! Befehle des Reiters „Ordner“: Regeln, Ordnerbaum, Äste, Ordner prüfen und
//! entfernen.

use std::path::PathBuf;
use std::sync::atomic::Ordering;

use registerwerk_core::{OnlineOrdner, OrdnerPruefung, Regeln, Stufe};
use registerwerk_core::anwendung::fehlermeldung::{Antwort, Fehlermeldung};
use registerwerk_core::Fehler;
use registerwerk_core::anwendung::{self, baum::BaumEintrag};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

use crate::konfig::{konfig_aendern, konfig_laden, regeln_laden, register_ordner};
use crate::system::im_system;
use crate::zustand::{blockierend, Pruefen, mit_leser, vorgang};

/// Eine Ordnerregel für die Oberfläche.
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
pub(crate) struct RegelZeile {
    /// Pfad relativ zum Cloud-Ordner, leer für den Cloud-Ordner selbst.
    pub(crate) ordner: String,
    pub(crate) stufe: Stufe,
}

pub(crate) fn zeilen(regeln: &Regeln) -> Vec<RegelZeile> {
    regeln.eintraege().map(|(ordner, stufe)| RegelZeile { ordner: ordner.to_string(), stufe }).collect()
}

/// Die Ordnerregeln aus `regeln.toml`.
#[tauri::command]
#[specta::specta]
pub(crate) async fn regeln_lesen(app: AppHandle) -> Antwort<Vec<RegelZeile>> {
    let (_, konfig) = konfig_laden(&app)?;
    let ordner = register_ordner(&app, &konfig)?;
    blockierend(move || regeln_laden(&konfig, &ordner).map(|r| zeilen(&r))).await
}

/// Schreibt die Ordnerregeln nach `regeln.toml`. Sie wirken beim nächsten
/// Einlesen des Dateibaums.
#[tauri::command]
#[specta::specta]
pub(crate) async fn regeln_speichern(app: AppHandle, regeln: Vec<RegelZeile>) -> Antwort<Vec<RegelZeile>> {
    let (_, konfig) = konfig_laden(&app)?;
    let ordner = register_ordner(&app, &konfig)?;
    blockierend(move || {
        let mut neu = Regeln::default();
        for zeile in &regeln {
            neu.setzen(&zeile.ordner, Some(zeile.stufe)).map_err(Fehlermeldung::from)?;
        }
        neu.speichern(&ordner).map_err(Fehlermeldung::from)?;
        Ok(zeilen(&neu))
    }).await
}

/// Die direkten Unterordner eines Ordners (Pfad im Register, `Ast/…`), mit
/// der Zahl der Dateien, die das Register dort kennt. Der leere Pfad liefert
/// die Äste: die dieses Geräts und die, die nur Regeln oder Register kennen.
#[tauri::command]
#[specta::specta]
pub(crate) async fn ordner_liste(app: AppHandle, ordner: String) -> Antwort<Vec<BaumEintrag>> {
    let (_, konfig) = konfig_laden(&app)?;
    let register = register_ordner(&app, &konfig)?;
    blockierend(move || anwendung::baum::ordner_liste(&konfig, &register, &ordner).map_err(Fehlermeldung::from)).await
}

/// Öffnet den Auswahldialog des Systems für einen Ordner. `None`, wenn
/// abgebrochen wurde.
#[tauri::command]
#[specta::specta]
pub(crate) async fn ordner_waehlen(app: AppHandle) -> Antwort<Option<String>> {
    use tauri_plugin_dialog::DialogExt;
    blockierend(move || {
        let wahl = app.dialog().file().set_title("Ordner für Registerwerk wählen").blocking_pick_folder();
        match wahl {
            Some(ordner) => ordner.into_path().map(|p| Some(p.display().to_string())).map_err(|e| e.to_string().into()),
            None => Ok(None),
        }
    }).await
}

/// Nimmt einen Ordner dieses Geräts als Ast auf. Ohne Namen heißt der Ast wie
/// der Ordner. Mit `zuweisen` bekommt ein Ast, den es schon gibt, auf diesem
/// Gerät diesen Ort.
#[tauri::command]
#[specta::specta]
pub(crate) async fn ast_hinzufuegen(app: AppHandle, ort: String, name: Option<String>, zuweisen: bool) -> Antwort<String> {
    blockierend(move || {
        let ort = PathBuf::from(ort);
        if !ort.is_dir() {
            return Err(Fehler::OrdnerFehlt(ort).into());
        }
        konfig_aendern(&app, |konfig| {
            if zuweisen {
                let name = registerwerk_core::konfiguration::ast_name(name.as_deref().unwrap_or_default())?;
                konfig.aeste.insert(name.clone(), ort);
                Ok(name)
            } else {
                konfig.ast_hinzufuegen(&ort, name.as_deref())
            }
        })
    }).await
}

/// Löst einen Ast von diesem Gerät: Sein Ort steht nicht mehr in der
/// Konfiguration. Regeln und Register bleiben unberührt.
#[tauri::command]
#[specta::specta]
pub(crate) async fn ast_loesen(app: AppHandle, name: String) -> Antwort<()> {
    blockierend(move || {
        konfig_aendern(&app, |konfig| {
            konfig.aeste.remove(&name);
            Ok(())
        })
    }).await
}

/// Entfernt einen Ordner, den es nicht mehr gibt, aus dem Register: seinen
/// Bestand samt Unterordnern und seine Regeln. Liefert die Zahl der
/// entfernten Dateien.
#[tauri::command]
#[specta::specta]
pub(crate) async fn ordner_entfernen(app: AppHandle, ordner: String) -> Antwort<u64> {
    let (_, konfig) = konfig_laden(&app)?;
    let register = register_ordner(&app, &konfig)?;
    vorgang(&app, move |_| anwendung::ordner::ordner_entfernen(&konfig, &register, &ordner).map_err(Fehlermeldung::from)).await
}

/// Zählt die Dateien eines Ordners samt Unterordnern nach Typ. Liest nur
/// Verzeichnisse, lädt nichts herunter und schreibt nichts.
#[tauri::command]
#[specta::specta]
pub(crate) async fn ordner_pruefen(app: AppHandle, ordner: String) -> Antwort<OrdnerPruefung> {
    let (_, konfig) = konfig_laden(&app)?;
    app.state::<Pruefen>().0.store(false, Ordering::SeqCst);
    let app2 = app.clone();
    blockierend(move || {
        registerwerk_core::dateibaum::ordner_pruefen(&konfig, &ordner, &app2.state::<Pruefen>().0)
            .map_err(Fehlermeldung::from)
    }).await
}

#[tauri::command]
#[specta::specta]
pub(crate) fn ordner_pruefen_abbrechen(zustand: State<'_, Pruefen>) {
    zustand.0.store(true, Ordering::SeqCst);
}

/// Ordner mit Dateien, die nur online liegen und deren Inhalt aussteht, mit
/// `vorschau` deren Vorschau aussteht.
#[tauri::command]
#[specta::specta]
pub(crate) async fn nur_online_ordner(app: AppHandle, vorschau: bool) -> Antwort<Vec<OnlineOrdner>> {
    blockierend(move || {
        mit_leser(&app, |r| {
            if vorschau { r.nur_online_ordner_vorschau() } else { r.nur_online_ordner() }.map_err(Fehlermeldung::from)
        })
    }).await
}

/// Zeigt einen Ordner des Cloud-Ordners im Finder bzw. Dateimanager, etwa um
/// ihn dort offline verfügbar zu machen.
#[tauri::command]
#[specta::specta]
pub(crate) async fn ordner_im_finder(app: AppHandle, ordner: String) -> Antwort<()> {
    let (_, konfig) = konfig_laden(&app)?;
    blockierend(move || im_system(&anwendung::pfade::ordner_ort(&konfig, &ordner).map_err(Fehlermeldung::from)?, true)).await
}
