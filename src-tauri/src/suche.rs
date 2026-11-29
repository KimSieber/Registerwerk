//! Befehle der Suche und Anzeige, dazu das Protokoll `vorschau://`.

use std::path::PathBuf;

use registerwerk_core::{Anfrage, DateiDetails, DateiVorschau, SeitenText, SuchErgebnis, SucheAngaben, Fehler};
use registerwerk_core::anwendung::fehlermeldung::{Antwort, Fehlermeldung};
use registerwerk_core::anwendung::pfade;
use tauri::http::{Request, Response, StatusCode};
use tauri::{AppHandle, UriSchemeResponder};

use crate::konfig::konfig_laden;
use crate::system::im_system;
use crate::zustand::{blockierend, mit_leser};

/// Dateien mit Vorschauen, deren Pfad alle Wörter von `muster` enthält,
/// mit `nur_ocr` nur solche mit erkanntem Text. Nur zum Prüfen, die Suche
/// folgt in Stufe 2.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dateien_mit_vorschau(app: AppHandle, muster: String, nur_ocr: bool) -> Antwort<Vec<DateiVorschau>> {
    blockierend(move || {
        mit_leser(&app, |r| r.dateien_mit_vorschau(&muster, nur_ocr, 100).map_err(Fehlermeldung::from))
    }).await
}

/// Eingebetteter und erkannter Text aller Seiten einer Datei.
#[tauri::command]
#[specta::specta]
pub(crate) async fn seitentexte(app: AppHandle, datei: i64) -> Antwort<Vec<SeitenText>> {
    blockierend(move || {
        mit_leser(&app, |r| r.seitentexte(datei).map_err(Fehlermeldung::from))
    }).await
}

/// Sucht Dokumente (Stufe 2).
#[tauri::command]
#[specta::specta]
pub(crate) async fn suchen(app: AppHandle, anfrage: Anfrage) -> Antwort<SuchErgebnis> {
    blockierend(move || mit_leser(&app, |r| r.suchen(&anfrage).map_err(Fehlermeldung::from))).await
}

/// Ordner, Dateitypen und Jahre für die Filter der Suche.
#[tauri::command]
#[specta::specta]
pub(crate) async fn suche_angaben(app: AppHandle) -> Antwort<SucheAngaben> {
    blockierend(move || mit_leser(&app, |r| r.suche_angaben().map_err(Fehlermeldung::from))).await
}

/// Angaben zu einer Datei für den Detailbereich.
#[tauri::command]
#[specta::specta]
pub(crate) async fn datei_details(app: AppHandle, datei: i64) -> Antwort<Option<DateiDetails>> {
    blockierend(move || {
        mit_leser(&app, |r| r.datei_details(datei).map_err(Fehlermeldung::from))
    }).await
}

/// Voller Pfad einer Datei im Cloud-Ordner dieses Geräts.
fn original_pfad(app: &AppHandle, datei: i64) -> Antwort<PathBuf> {
    let (_, konfig) = konfig_laden(app)?;
    let d = mit_leser(app, |r| r.datei_details(datei).map_err(Fehlermeldung::from))?
        .ok_or_else(|| Fehler::NichtImRegister.to_string())?;
    pfade::original_ort(&konfig, &d.pfad).map_err(Fehlermeldung::from)
}

/// Öffnet das Original mit dem Standardprogramm.
#[tauri::command]
#[specta::specta]
pub(crate) async fn original_oeffnen(app: AppHandle, datei: i64) -> Antwort<()> {
    blockierend(move || im_system(&original_pfad(&app, datei)?, false)).await
}

/// Zeigt das Original im Finder bzw. Dateimanager.
#[tauri::command]
#[specta::specta]
pub(crate) async fn im_finder_zeigen(app: AppHandle, datei: i64) -> Antwort<()> {
    blockierend(move || im_system(&original_pfad(&app, datei)?, true)).await
}

/// Liefert eine Vorschau für `vorschau://localhost/<datei>/<seite>`.
/// Läuft außerhalb des Fensters, damit das Lesen die Oberfläche nicht aufhält.
pub(crate) fn vorschau_protokoll(app: AppHandle, anfrage: Request<Vec<u8>>, antwort: UriSchemeResponder) {
    tauri::async_runtime::spawn_blocking(move || {
        let ergebnis = match pfade::vorschau_adresse(anfrage.uri().path()) {
            Some((datei, seite)) => mit_leser(&app, |r| r.vorschau(datei, seite).map_err(Fehlermeldung::from)),
            None => Ok(None),
        };
        let fertig = match ergebnis {
            Ok(Some(avif)) => Response::builder()
                .header("Content-Type", "image/avif")
                // Entschlüsselte Vorschauen nicht im Cache der Web-Ansicht auf
                // der Festplatte ablegen (v0.1.4, vorher eine Stunde)
                .header("Cache-Control", "no-store")
                .body(avif),
            Ok(None) => Response::builder().status(StatusCode::NOT_FOUND).body(Vec::new()),
            Err(fehler) => Response::builder().status(StatusCode::INTERNAL_SERVER_ERROR).body(fehler.meldung.into_bytes()),
        };
        antwort.respond(fertig.expect("gültige Antwort"));
    });
}
