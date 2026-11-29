//! Drossel für Fortschrittsmeldungen an die Oberfläche (v0.1.7).
//!
//! Die Läufe des Kerns melden jede Datei. Die Oberfläche braucht höchstens
//! etwa zehn Meldungen je Sekunde, dazu jedes Ende und jeden Schrittwechsel.
//! Bis v0.1.6 stand diese Abwägung achtmal in der Hülle.

use std::time::{Duration, Instant};

/// Abstand zwischen zwei Meldungen im Betrieb.
pub const ABSTAND: Duration = Duration::from_millis(100);

/// Lässt Meldungen höchstens im festen Abstand durch, wichtige immer.
#[derive(Debug, Clone)]
pub struct Drossel {
    abstand: Duration,
    zuletzt: Option<Instant>,
}

impl Default for Drossel {
    fn default() -> Self {
        Drossel::neu(ABSTAND)
    }
}

impl Drossel {
    /// Drossel mit eigenem Abstand. Die erste Meldung geht immer durch.
    pub fn neu(abstand: Duration) -> Self {
        Drossel { abstand, zuletzt: None }
    }

    /// Soll diese Meldung raus? `immer` für Ende und Schrittwechsel.
    pub fn durchlassen(&mut self, immer: bool) -> bool {
        self.durchlassen_um(immer, Instant::now())
    }

    fn durchlassen_um(&mut self, immer: bool, jetzt: Instant) -> bool {
        let faellig = self.zuletzt.is_none_or(|z| jetzt.duration_since(z) >= self.abstand);
        if immer || faellig {
            self.zuletzt = Some(jetzt);
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn erste_meldung_geht_durch() {
        assert!(Drossel::default().durchlassen(false));
    }

    #[test]
    fn haelt_meldungen_im_abstand_zurueck() {
        let mut d = Drossel::neu(Duration::from_millis(100));
        let t = Instant::now();
        assert!(d.durchlassen_um(false, t));
        assert!(!d.durchlassen_um(false, t + Duration::from_millis(50)));
        assert!(d.durchlassen_um(false, t + Duration::from_millis(100)));
        assert!(!d.durchlassen_um(false, t + Duration::from_millis(150)));
    }

    #[test]
    fn wichtige_meldung_geht_immer_durch_und_zaehlt() {
        let mut d = Drossel::neu(Duration::from_millis(100));
        let t = Instant::now();
        assert!(d.durchlassen_um(false, t));
        assert!(d.durchlassen_um(true, t + Duration::from_millis(10)));
        // Der Abstand zählt ab der wichtigen Meldung
        assert!(!d.durchlassen_um(false, t + Duration::from_millis(105)));
        assert!(d.durchlassen_um(false, t + Duration::from_millis(110)));
    }
}
