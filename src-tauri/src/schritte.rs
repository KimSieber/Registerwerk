//! Befehle der einzelnen Schritte unter „Einzelheiten“: Inhalte, Vorschauen,
//! OCR, Textebene, Suchindex.

use registerwerk_core::anwendung::fehlermeldung::{Antwort, Fehlermeldung};
use registerwerk_core::{
    Fortschritt, InhaltErgebnis, OcrErgebnis, Register, SucheAufbau,
    TextebeneErgebnis, VorschauErgebnis,
};
use registerwerk_core::anwendung::Belegung;
use tauri::ipc::Channel;
use tauri::{AppHandle, State};

use crate::konfig::{konfig_laden, pdfium_noetig, probelauf_ordner, register_ordner, tessdata_noetig};
use crate::zustand::{index_nachfuehren, melder, vorgang};

/// Liest die Inhalte aller ausstehenden PDFs ins Register. Meldet den
/// Fortschritt über `kanal`, höchstens etwa zehnmal je Sekunde.
#[tauri::command]
#[specta::specta]
pub(crate) async fn inhalte_lesen(
    app: AppHandle,
    kanal: Channel<Fortschritt>,
) -> Antwort<InhaltErgebnis> {
    let (_, konfig) = konfig_laden(&app)?;
    let ordner = register_ordner(&app, &konfig)?;
    let pdfium = pdfium_noetig(&app)?;
    vorgang(&app, move |belegung| {
        let mut register = Register::oeffnen(&ordner).map_err(Fehlermeldung::from)?;
        let e = registerwerk_core::inhalte_lesen(&konfig, &mut register, &pdfium, melder(kanal), belegung.abbrechen())
        .map_err(Fehlermeldung::from)?;
        index_nachfuehren(&mut register, belegung.abbrechen())?;
        Ok(e)
    })
    .await
}

/// Bittet einen laufenden Vorgang, nach der aktuellen Datei anzuhalten.
#[tauri::command]
#[specta::specta]
pub(crate) fn inhalte_abbrechen(belegung: State<'_, Belegung>) {
    belegung.abbrechen_anfordern();
}

/// Erzeugt die Vorschauen aller ausstehenden PDFs. Meldet den Fortschritt
/// über `kanal`, höchstens etwa zehnmal je Sekunde. Abbrechen über
/// `inhalte_abbrechen`.
#[tauri::command]
#[specta::specta]
pub(crate) async fn vorschauen_erzeugen(
    app: AppHandle,
    kanal: Channel<Fortschritt>,
) -> Antwort<VorschauErgebnis> {
    let (_, konfig) = konfig_laden(&app)?;
    let ordner = register_ordner(&app, &konfig)?;
    let pdfium = pdfium_noetig(&app)?;
    vorgang(&app, move |belegung| {
        let mut register = Register::oeffnen(&ordner).map_err(Fehlermeldung::from)?;
        let e = registerwerk_core::vorschauen_erzeugen(&konfig, &mut register, &pdfium, melder(kanal), belegung.abbrechen())
        .map_err(Fehlermeldung::from)?;
        index_nachfuehren(&mut register, belegung.abbrechen())?;
        Ok(e)
    })
    .await
}

/// Erkennt den Text aller Seiten ohne Text samt Lage der Wörter. Meldet den
/// Fortschritt über `kanal`, höchstens etwa zehnmal je Sekunde. Abbrechen über
/// `inhalte_abbrechen`. Schreibt nur ins Register, die PDFs bleiben unverändert.
#[tauri::command]
#[specta::specta]
pub(crate) async fn ocr_ausfuehren(
    app: AppHandle,
    kanal: Channel<Fortschritt>,
) -> Antwort<OcrErgebnis> {
    let (_, konfig) = konfig_laden(&app)?;
    let ordner = register_ordner(&app, &konfig)?;
    let pdfium = pdfium_noetig(&app)?;
    let tessdata = tessdata_noetig(&app)?;
    vorgang(&app, move |belegung| {
        let mut register = Register::oeffnen(&ordner).map_err(Fehlermeldung::from)?;
        let e = registerwerk_core::ocr_ausfuehren(&konfig, &mut register, &pdfium, &tessdata, melder(kanal), belegung.abbrechen())
        .map_err(Fehlermeldung::from)?;
        index_nachfuehren(&mut register, belegung.abbrechen())?;
        Ok(e)
    })
    .await
}

/// Schreibt den erkannten Text als unsichtbare Textebene in die Scans. Mit
/// `probelauf` entstehen nur Kopien (siehe `probelauf_ordner`), Originale
/// und Register bleiben unberührt. Mit `eine` endet der Lauf nach der ersten
/// geschriebenen Datei. Meldet den Fortschritt über `kanal`. Abbrechen über
/// `inhalte_abbrechen`.
#[tauri::command]
#[specta::specta]
pub(crate) async fn textebene_schreiben(
    app: AppHandle,
    probelauf: bool,
    eine: bool,
    kanal: Channel<Fortschritt>,
) -> Antwort<TextebeneErgebnis> {
    let (_, konfig) = konfig_laden(&app)?;
    let ordner = register_ordner(&app, &konfig)?;
    let pdfium = pdfium_noetig(&app)?;
    let ziel = if probelauf { Some(probelauf_ordner(&app)?) } else { None };
    vorgang(&app, move |belegung| {
        let mut register = Register::oeffnen(&ordner).map_err(Fehlermeldung::from)?;
        let e = registerwerk_core::textebene_schreiben(
            &konfig,
            &mut register,
            &pdfium,
            ziel.as_deref(),
            eine.then_some(1),
            melder(kanal),
            belegung.abbrechen(),
        )
        .map_err(Fehlermeldung::from)?;
        index_nachfuehren(&mut register, belegung.abbrechen())?;
        Ok(e)
    })
    .await
}

/// Baut den Suchindex für alle Dateien auf, deren Index fehlt oder veraltet
/// ist. Meldet den Fortschritt über `kanal`. Abbrechen über `inhalte_abbrechen`.
#[tauri::command]
#[specta::specta]
pub(crate) async fn suche_aufbauen(app: AppHandle, kanal: Channel<Fortschritt>) -> Antwort<SucheAufbau> {
    let (_, konfig) = konfig_laden(&app)?;
    let ordner = register_ordner(&app, &konfig)?;
    vorgang(&app, move |belegung| {
        let mut register = Register::oeffnen(&ordner).map_err(Fehlermeldung::from)?;
        register
            .suche_aktualisieren(
                |f| {
                    let _ = kanal.send(f.clone());
                },
                belegung.abbrechen(),
            )
            .map_err(Fehlermeldung::from)
    })
    .await
}
