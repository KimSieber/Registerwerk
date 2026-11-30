//! Befehle des Delta-Laufs: Dateibaum einlesen, prüfen, Dateilisten,
//! verarbeiten.

use std::sync::atomic::AtomicBool;
use std::time::Instant;

use registerwerk_core::{AblaufErgebnis, DeltaDatei, DeltaUebersicht, Meldung, LaufErgebnis, Register};
use registerwerk_core::anwendung::fehlermeldung::{Antwort, Fehlermeldung};
use registerwerk_core::Fehler;
use registerwerk_core::anwendung::{Belegung, Drossel};
use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};

use crate::konfig::{konfig_laden, pdfium_noetig, regeln_laden, register_ordner, tessdata_noetig};
use crate::zustand::{DeltaStand, blockierend, vorgang};

/// Antwort der Deltaprüfung für die Oberfläche.
#[derive(Serialize, specta::Type)]
pub(crate) struct DeltaAntwort {
    pub(crate) lauf: LaufErgebnis,
    pub(crate) uebersicht: DeltaUebersicht,
    pub(crate) nur_namen: u64,
    /// Zeitpunkt der Prüfung, Sekunden seit 1970.
    pub(crate) geprueft: u64,
}

/// Liest den Dateibaum der Ordner mit Regel ins Register.
///
/// Würde der Abgleich wegen der Regeln Text und Vorschauen entfernen, ändert
/// er ohne `bestaetigt` nichts. Das Ergebnis trägt dann `probe` und nennt, was
/// entfernt würde. Die Oberfläche fragt nach und ruft erneut mit `bestaetigt`.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dateibaum_einlesen(app: AppHandle, bestaetigt: bool) -> Antwort<LaufErgebnis> {
    let (_, konfig) = konfig_laden(&app)?;
    let ordner = register_ordner(&app, &konfig)?;
    vorgang(&app, move |_| {
        let regeln = regeln_laden(&konfig, &ordner)?;
        let mut register = Register::oeffnen(&ordner).map_err(Fehlermeldung::from)?;
        let lauf = registerwerk_core::dateibaum_einlesen(&konfig, &regeln, &mut register, bestaetigt)
            .map_err(Fehlermeldung::from)?;
        if !lauf.probe {
            // Neue Dateien sind sofort über ihren Namen auffindbar
            register.suche_aktualisieren(|_| {}, &AtomicBool::new(false)).map_err(Fehlermeldung::from)?;
        }
        Ok(lauf)
    })
    .await
}

/// Prüft, was ansteht (v0.0.8): Dateibaum als Probe, dazu je Datei die
/// anstehenden Schritte. Ändert nichts. Läuft gerade ein Vorgang, gibt es
/// einen Fehler, die Oberfläche zeigt dann den letzten Stand.
#[tauri::command]
#[specta::specta]
pub(crate) async fn delta_pruefen(app: AppHandle) -> Antwort<DeltaAntwort> {
    let (_, konfig) = konfig_laden(&app)?;
    let ordner = register_ordner(&app, &konfig)?;
    let app2 = app.clone();
    blockierend(move || {
        let belegung = app2.state::<Belegung>();
        let _beleg = belegung.pruefung_belegen()?;
        let regeln = regeln_laden(&konfig, &ordner)?;
        let mut register = Register::oeffnen_lesend(&ordner).map_err(Fehlermeldung::from)?;
        let start = Instant::now();
        let stand = registerwerk_core::pruefstand::pruefen(
            &konfig,
            &regeln,
            &mut register,
            &ordner,
            belegung.pruefung_abbrechen(),
        )
        .map_err(Fehlermeldung::from)?;
        eprintln!("Prüfung: {} ms{}", start.elapsed().as_millis(), if stand.is_none() { ", angehalten" } else { "" });
        let stand = stand.ok_or(Fehler::PruefungAngehalten)?;
        let delta = &stand.delta;
        let antwort = DeltaAntwort {
            lauf: delta.lauf.clone(),
            uebersicht: delta.uebersicht(),
            nur_namen: delta.nur_namen,
            geprueft: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
        };
        if let Ok(mut letzte) = app2.state::<DeltaStand>().0.lock() {
            *letzte = Some(std::sync::Arc::new(stand));
        }
        Ok(antwort)
    })
    .await
}

/// Hält die laufende Prüfung des Dateibaums an (v0.1.0).
#[tauri::command]
#[specta::specta]
pub(crate) async fn pruefung_anhalten(app: AppHandle) -> Antwort<()> {
    blockierend(move || {
        app.state::<Belegung>().pruefung_anhalten();
        Ok(())
    })
    .await
}

/// Die Dateien der letzten Deltaprüfung direkt in `ordner`.
#[tauri::command]
#[specta::specta]
pub(crate) fn delta_dateien(zustand: State<'_, DeltaStand>, ordner: String) -> Vec<DeltaDatei> {
    zustand.0.lock().ok().and_then(|d| d.as_ref().map(|d| d.delta.dateien_in(&ordner))).unwrap_or_default()
}

/// Dateien der letzten Deltaprüfung nach Art, wahlweise nur in `ordner`
/// samt Unterordnern. Höchstens 2.000, dazu die Gesamtzahl.
#[tauri::command]
#[specta::specta]
pub(crate) fn delta_liste(
    zustand: State<'_, DeltaStand>,
    filter: registerwerk_core::ablauf::Filter,
    ordner: Option<String>,
) -> (Vec<DeltaDatei>, u64) {
    zustand
        .0
        .lock()
        .ok()
        .and_then(|d| d.as_ref().map(|d| d.delta.liste(filter, ordner.as_deref())))
        .unwrap_or_default()
}

/// Delta-Lauf (v0.0.8): nimmt auf, lädt "nur online"-Dateien der Auswahl und
/// führt sie durch alle Schritte. Entfernt nichts. Meldet den Fortschritt
/// über `kanal`. Anhalten über `inhalte_abbrechen`.
#[tauri::command]
#[specta::specta]
pub(crate) async fn verarbeiten(
    app: AppHandle,
    ausgeschlossen: Vec<String>,
    ohne_online: bool,
    entfernen: bool,
    kanal: Channel<Meldung>,
) -> Antwort<AblaufErgebnis> {
    let (_, konfig) = konfig_laden(&app)?;
    let ordner = register_ordner(&app, &konfig)?;
    let pdfium = pdfium_noetig(&app)?;
    let tessdata = tessdata_noetig(&app)?;
    let onlineonly = crate::konfig::onlineonly();
    let letzte = app.state::<DeltaStand>().0.lock().ok().and_then(|s| s.clone());
    vorgang(&app, move |belegung| {
        let regeln = regeln_laden(&konfig, &ordner)?;
        // Die letzte Prüfung, wenn sie noch gilt (v0.1.8). Geprüft, bevor das
        // Register zum Schreiben geöffnet wird.
        let pruefung = letzte.filter(|p| p.gilt(&konfig, &regeln, &ordner));
        let mut register = Register::oeffnen(&ordner).map_err(Fehlermeldung::from)?;
        let mut drossel = Drossel::default();
        let mut schritt = None;
        let e = registerwerk_core::verarbeiten(
            &konfig,
            &regeln,
            &mut register,
            &pdfium,
            &tessdata,
            onlineonly.as_deref().map_err(String::as_str),
            &ausgeschlossen,
            ohne_online,
            entfernen,
            pruefung.as_deref(),
            |m| {
                // Jeder Schrittwechsel und jedes Ende wird gemeldet
                if drossel.durchlassen(schritt != Some(m.schritt) || m.erledigt == m.gesamt) {
                    schritt = Some(m.schritt);
                    let _ = kanal.send(m.clone());
                }
            },
            belegung.weiter(),
            belegung.abbrechen(),
        )
        .map_err(Fehlermeldung::from)?;
        let _ = kanal.send(Meldung { schritt: registerwerk_core::Schritt::Suche, erledigt: 0, gesamt: 1, datei: String::new() });
        register.suche_aktualisieren(|_| {}, &AtomicBool::new(false)).map_err(Fehlermeldung::from)?;
        Ok(e)
    })
    .await
}

/// Delta-Lauf: nicht weiter auf Dateien aus der Cloud warten, mit den
/// vorhandenen weitermachen. Die übrigen bleiben offen.
#[tauri::command]
#[specta::specta]
pub(crate) fn laden_ueberspringen(belegung: State<'_, Belegung>) {
    belegung.weiter_anfordern();
}
