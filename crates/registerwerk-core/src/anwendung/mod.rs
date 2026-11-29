//! Was eine Oberfläche über dem Kern braucht (v0.1.7).
//!
//! Bis v0.1.6 stand das in der Tauri-Hülle (`src-tauri/src/main.rs`) und
//! hatte keine Tests. Hier liegt es ohne Tauri-Typen: heute für die
//! Tauri-Anwendung, später auch für eine Web-Oberfläche (Konzept,
//! Abschnitt 4). Die Hülle reicht nur noch Aufrufe durch.

pub mod baum;
pub mod belegung;
pub mod drossel;
pub mod fehlermeldung;
pub mod kennzahlen;
pub mod konfig;
pub mod ordner;
pub mod pfade;
pub mod register_wahl;
pub mod schluessel;

pub use belegung::{Beleg, Belegung};
pub use drossel::Drossel;

use std::sync::{LockResult, MutexGuard};

/// Sperre auch dann nehmen, wenn ein anderer Faden mit ihr in der Hand
/// abgestürzt ist („vergiftet“). Für Sperren, deren Daten danach stimmig
/// bleiben: Die Konfiguration wird in einem Schritt ersetzt, die Liste der
/// gefragten Ordner ist nur ein Merker.
pub(crate) fn ohne_gift<T>(sperre: LockResult<MutexGuard<'_, T>>) -> MutexGuard<'_, T> {
    match sperre {
        Ok(s) => s,
        Err(gift) => gift.into_inner(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn vergiftete_sperre_bleibt_nutzbar() {
        let m = Arc::new(Mutex::new(1));
        let m2 = m.clone();
        let _ = std::thread::spawn(move || {
            let _s = m2.lock().unwrap();
            panic!("Absturz mit der Sperre in der Hand");
        })
        .join();
        assert!(m.is_poisoned());
        *ohne_gift(m.lock()) += 1;
        assert_eq!(*ohne_gift(m.lock()), 2);
    }
}
