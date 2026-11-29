//! Gemeinsamer Zustand der Hülle: Belegung, Leser der Suche, letzte Prüfung und
//! Hilfen für Befehle, die im Hintergrund laufen.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use registerwerk_core::pruefstand::Pruefstand;
use registerwerk_core::{Fortschritt, Register};
use registerwerk_core::anwendung::fehlermeldung::{Antwort, Fehlermeldung};
use registerwerk_core::Fehler;
use registerwerk_core::anwendung::{Belegung, Drossel};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager};

use crate::konfig::{konfig_laden, register_ordner};

/// Wartet blockierend auf `f` in einem eigenen Faden, damit die Oberfläche
/// nicht hängt.
pub(crate) async fn blockierend<T: Send + 'static>(f: impl FnOnce() -> Antwort<T> + Send + 'static) -> Antwort<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

/// Führt einen schreibenden Vorgang aus: belegt das Register
/// (`anwendung::Belegung`), ruft `f` und gibt es danach in jedem Fall frei.
/// Danach öffnet die Suche das Register neu.
pub(crate) async fn vorgang<T: Send + 'static>(
    app: &AppHandle,
    f: impl FnOnce(&Belegung) -> Antwort<T> + Send + 'static,
) -> Antwort<T> {
    let app2 = app.clone();
    let ergebnis = blockierend(move || {
        let belegung = app2.state::<Belegung>();
        let _beleg = belegung.belegen().map_err(Fehlermeldung::from)?;
        f(&belegung)
    })
    .await;
    leser_zuruecksetzen(app);
    ergebnis
}

/// Leitet Fortschritt gedrosselt an die Oberfläche weiter (`anwendung::Drossel`).
pub(crate) fn melder(kanal: Channel<Fortschritt>) -> impl FnMut(&Fortschritt) {
    let mut drossel = Drossel::default();
    move |f| {
        if drossel.durchlassen(f.erledigt == f.gesamt) {
            let _ = kanal.send(f.clone());
        }
    }
}

/// Ergebnis der letzten Deltaprüfung (v0.0.8). Die Dateien bleiben hier,
/// die Oberfläche holt sie je Ordner beim Aufklappen. Seit v0.1.8 mit dem
/// Durchlauf, den „Verarbeiten“ übernimmt.
#[derive(Default)]
pub(crate) struct DeltaStand(pub(crate) Mutex<Option<Arc<Pruefstand>>>);

/// Abbruch einer laufenden Ordnerprüfung.
#[derive(Default)]
pub(crate) struct Pruefen(pub(crate) AtomicBool);

/// Geöffnetes Register zum Lesen der Vorschauen, mit seinem Ordner.
#[derive(Default)]
pub(crate) struct Leser(pub(crate) Mutex<Option<(PathBuf, Register)>>);

/// Schließt das Register zum Lesen. Der nächste Zugriff öffnet es neu und
/// sieht damit auch eine neue Wortliste.
pub(crate) fn leser_zuruecksetzen(app: &AppHandle) {
    if let Ok(mut offen) = app.state::<Leser>().0.lock() {
        *offen = None;
    }
}

/// Führt `f` mit dem Register zum Lesen aus. Öffnet es beim ersten Aufruf und
/// erneut, wenn sich der Register-Ordner geändert hat.
pub(crate) fn mit_leser<T>(app: &AppHandle, f: impl FnOnce(&Register) -> Antwort<T>) -> Antwort<T> {
    let (_, konfig) = konfig_laden(app)?;
    let ordner = register_ordner(app, &konfig)?;
    let leser = app.state::<Leser>();
    let mut offen = leser.0.lock().map_err(|e| e.to_string())?;
    if offen.as_ref().map(|(o, _)| o != &ordner).unwrap_or(true) {
        if !ordner.join(registerwerk_core::register::DATEINAME).is_file() {
            return Err(Fehler::KeinRegister.into());
        }
        let register = Register::oeffnen_lesend(&ordner).map_err(Fehlermeldung::from)?;
        *offen = Some((ordner, register));
    }
    f(&offen.as_ref().expect("eben geöffnet").1)
}

/// Führt den Suchindex nach einem Lauf nach, außer der Lauf wurde abgebrochen.
pub(crate) fn index_nachfuehren(register: &mut Register, abbrechen: &AtomicBool) -> Antwort<()> {
    if abbrechen.load(Ordering::SeqCst) {
        return Ok(());
    }
    register.suche_aktualisieren(|_| {}, abbrechen).map(|_| ()).map_err(Fehlermeldung::from)
}
