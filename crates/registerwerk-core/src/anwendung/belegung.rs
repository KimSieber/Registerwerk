//! Belegung des Registers durch einen schreibenden Vorgang (v0.1.7, bis
//! v0.1.6 `Lesen` in der Hülle).
//!
//! Es läuft höchstens ein Vorgang, der ins Register schreibt: Einlesen,
//! Verarbeiten, Inhalte, Vorschauen, OCR, Textebene, Suchindex, Aufteilen,
//! Verschlüsseln. Die Prüfung beim Start (Deltaanalyse) belegt das Register
//! ebenfalls, ändert aber nichts. Ein schreibender Vorgang wartet deshalb auf
//! sie, statt abgewiesen zu werden.
//!
//! Belegt wird über einen [`Beleg`]. Er gibt das Register frei, sobald er
//! endet, auch bei einem Fehler oder einer Panik. Bis v0.1.6 setzte jeder
//! Befehl die Belegung von Hand zurück.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::{Ergebnis, Fehler};

/// Wartezeiten der Belegung. Im Betrieb [`Zeiten::default`], Tests verkürzen sie.
#[derive(Debug, Clone, Copy)]
struct Zeiten {
    /// So lange gilt eine Belegung ohne Kennung der Prüfung noch als
    /// mögliche Prüfung: Die Prüfung setzt ihre Kennung kurz nach dem Belegen.
    kennung: Duration,
    /// Höchstens so lange wird auf die Prüfung gewartet.
    pruefung: Duration,
    /// Höchstens so lange wird auf das Anhalten der Prüfung gewartet.
    anhalten: Duration,
    /// Abstand zwischen zwei Blicken auf die Belegung.
    takt: Duration,
}

impl Default for Zeiten {
    fn default() -> Self {
        Zeiten {
            kennung: Duration::from_millis(300),
            pruefung: Duration::from_secs(120),
            anhalten: Duration::from_secs(60),
            takt: Duration::from_millis(50),
        }
    }
}

/// Zustand der Belegung. Die Anwendung hält genau einen.
#[derive(Debug, Default)]
pub struct Belegung {
    laeuft: AtomicBool,
    /// Die Belegung gehört der Prüfung.
    prueft: AtomicBool,
    abbrechen: AtomicBool,
    /// Delta-Lauf: nicht weiter auf Dateien aus der Cloud warten (v0.0.8).
    weiter: AtomicBool,
    /// Die Prüfung anhalten (v0.1.0), etwa wenn Kim ein anderes Register wählt.
    pruefung_abbrechen: AtomicBool,
    zeiten: Zeiten,
}

/// Ein belegtes Register. Gibt es frei, sobald er endet.
#[derive(Debug)]
#[must_use = "ohne Beleg ist das Register sofort wieder frei"]
pub struct Beleg<'a> {
    belegung: &'a Belegung,
    pruefung: bool,
}

impl Drop for Beleg<'_> {
    fn drop(&mut self) {
        if self.pruefung {
            self.belegung.prueft.store(false, Ordering::SeqCst);
        }
        self.belegung.laeuft.store(false, Ordering::SeqCst);
    }
}

impl Belegung {
    /// Belegt das Register für einen schreibenden Vorgang. Läuft gerade die
    /// Prüfung, wird auf sie gewartet: Sie ändert nichts und ist meist nach
    /// wenigen Sekunden fertig. Läuft ein anderer Vorgang, gibt es einen
    /// Fehler. Setzt Abbrechen und „nicht warten“ zurück. Blockiert, also
    /// nicht im Faden der Oberfläche aufrufen.
    pub fn belegen(&self) -> Ergebnis<Beleg<'_>> {
        let start = Instant::now();
        loop {
            if !self.laeuft.swap(true, Ordering::SeqCst) {
                self.abbrechen.store(false, Ordering::SeqCst);
                self.weiter.store(false, Ordering::SeqCst);
                return Ok(Beleg { belegung: self, pruefung: false });
            }
            if !self.prueft.load(Ordering::SeqCst) && start.elapsed() > self.zeiten.kennung {
                return Err(Fehler::VorgangLaeuft);
            }
            if start.elapsed() > self.zeiten.pruefung {
                return Err(Fehler::PruefungDauert);
            }
            std::thread::sleep(self.zeiten.takt);
        }
    }

    /// Belegt das Register für die Prüfung. Wartet nicht: Läuft schon ein
    /// Vorgang, gibt es einen Fehler, und die Oberfläche zeigt den letzten Stand.
    pub fn pruefung_belegen(&self) -> Ergebnis<Beleg<'_>> {
        if self.laeuft.swap(true, Ordering::SeqCst) {
            return Err(Fehler::VorgangLaeuft);
        }
        self.prueft.store(true, Ordering::SeqCst);
        self.pruefung_abbrechen.store(false, Ordering::SeqCst);
        Ok(Beleg { belegung: self, pruefung: true })
    }

    /// Hält eine laufende Prüfung an und wartet, bis sie endet, höchstens
    /// eine Minute. Andere Vorgänge bleiben unberührt. Blockiert.
    pub fn pruefung_anhalten(&self) {
        if !self.prueft.load(Ordering::SeqCst) {
            return;
        }
        self.pruefung_abbrechen.store(true, Ordering::SeqCst);
        let start = Instant::now();
        while self.prueft.load(Ordering::SeqCst) && start.elapsed() < self.zeiten.anhalten {
            std::thread::sleep(self.zeiten.takt);
        }
    }

    /// Hält die Prüfung an und stellt sicher, dass kein anderer Vorgang
    /// läuft. Für Schritte, die das Register nicht schreiben, aber nicht
    /// mitten in einen Vorgang fallen dürfen (Register wählen, Schlüssel
    /// entfernen). Belegt nichts. Blockiert.
    pub fn frei_nach_anhalten(&self) -> Ergebnis<()> {
        self.pruefung_anhalten();
        if self.laeuft.load(Ordering::SeqCst) {
            return Err(Fehler::VorgangLaeuftAbwarten);
        }
        Ok(())
    }

    /// Bittet den laufenden Vorgang, nach der aktuellen Datei anzuhalten.
    pub fn abbrechen_anfordern(&self) {
        self.abbrechen.store(true, Ordering::SeqCst);
    }

    /// Delta-Lauf: nicht weiter auf Dateien aus der Cloud warten.
    pub fn weiter_anfordern(&self) {
        self.weiter.store(true, Ordering::SeqCst);
    }

    /// Merker „abbrechen“ für die Läufe des Kerns.
    pub fn abbrechen(&self) -> &AtomicBool {
        &self.abbrechen
    }

    /// Merker „nicht weiter warten“ für den Delta-Lauf.
    pub fn weiter(&self) -> &AtomicBool {
        &self.weiter
    }

    /// Merker „Prüfung anhalten“ für die Prüfung.
    pub fn pruefung_abbrechen(&self) -> &AtomicBool {
        &self.pruefung_abbrechen
    }

    /// Ist das Register gerade belegt?
    pub fn belegt(&self) -> bool {
        self.laeuft.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// Belegung mit kurzen Wartezeiten.
    fn schnell() -> Belegung {
        Belegung {
            zeiten: Zeiten {
                kennung: Duration::from_millis(30),
                pruefung: Duration::from_millis(300),
                anhalten: Duration::from_millis(300),
                takt: Duration::from_millis(5),
            },
            ..Belegung::default()
        }
    }

    #[test]
    fn beleg_gibt_beim_ende_frei() {
        let b = schnell();
        {
            let _beleg = b.belegen().unwrap();
            assert!(b.belegt());
        }
        assert!(!b.belegt());
        let _wieder = b.belegen().unwrap();
    }

    #[test]
    fn beleg_gibt_auch_bei_panik_frei() {
        let b = Arc::new(schnell());
        let b2 = b.clone();
        let faden = std::thread::spawn(move || {
            let _beleg = b2.belegen().unwrap();
            panic!("Vorgang scheitert");
        });
        assert!(faden.join().is_err());
        assert!(!b.belegt());
    }

    #[test]
    fn zweiter_vorgang_wird_abgewiesen() {
        let b = schnell();
        let _erster = b.belegen().unwrap();
        assert!(matches!(b.belegen(), Err(Fehler::VorgangLaeuft)));
        assert!(matches!(b.pruefung_belegen(), Err(Fehler::VorgangLaeuft)));
    }

    #[test]
    fn belegen_setzt_merker_zurueck() {
        let b = schnell();
        b.abbrechen_anfordern();
        b.weiter_anfordern();
        let _beleg = b.belegen().unwrap();
        assert!(!b.abbrechen().load(Ordering::SeqCst));
        assert!(!b.weiter().load(Ordering::SeqCst));
    }

    #[test]
    fn vorgang_wartet_auf_die_pruefung() {
        let b = Arc::new(schnell());
        let pruefung = b.pruefung_belegen().unwrap();
        let b2 = b.clone();
        let wartend = std::thread::spawn(move || b2.belegen().map(|_| ()).is_ok());
        std::thread::sleep(Duration::from_millis(60));
        drop(pruefung);
        assert!(wartend.join().unwrap(), "nach der Prüfung darf der Vorgang belegen");
    }

    #[test]
    fn zu_lange_pruefung_meldet_fehler() {
        let b = schnell();
        let _pruefung = b.pruefung_belegen().unwrap();
        assert!(matches!(b.belegen(), Err(Fehler::PruefungDauert)));
    }

    #[test]
    fn pruefung_setzt_ihre_kennung_zurueck() {
        let b = schnell();
        b.pruefung_abbrechen().store(true, Ordering::SeqCst);
        {
            let _p = b.pruefung_belegen().unwrap();
            assert!(!b.pruefung_abbrechen().load(Ordering::SeqCst));
            assert!(b.prueft.load(Ordering::SeqCst));
        }
        assert!(!b.prueft.load(Ordering::SeqCst));
        assert!(!b.belegt());
    }

    #[test]
    fn anhalten_wartet_bis_die_pruefung_endet() {
        let b = Arc::new(schnell());
        let b2 = b.clone();
        let (los, bereit) = std::sync::mpsc::channel();
        let pruefung = std::thread::spawn(move || {
            let _p = b2.pruefung_belegen().unwrap();
            los.send(()).unwrap();
            while !b2.pruefung_abbrechen().load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(5));
            }
        });
        bereit.recv().unwrap();
        b.pruefung_anhalten();
        assert!(!b.belegt());
        assert!(b.frei_nach_anhalten().is_ok());
        pruefung.join().unwrap();
    }

    #[test]
    fn anhalten_ohne_pruefung_tut_nichts() {
        let b = schnell();
        b.pruefung_anhalten();
        assert!(!b.pruefung_abbrechen().load(Ordering::SeqCst));
    }

    #[test]
    fn anhalten_gibt_nach_der_wartezeit_auf() {
        let b = schnell();
        let _p = b.pruefung_belegen().unwrap();
        let start = Instant::now();
        b.pruefung_anhalten();
        assert!(start.elapsed() >= Duration::from_millis(300));
        assert!(matches!(b.frei_nach_anhalten(), Err(Fehler::VorgangLaeuftAbwarten)));
    }

    #[test]
    fn frei_nach_anhalten_meldet_laufenden_vorgang() {
        let b = schnell();
        let _beleg = b.belegen().unwrap();
        assert!(matches!(b.frei_nach_anhalten(), Err(Fehler::VorgangLaeuftAbwarten)));
    }
}
