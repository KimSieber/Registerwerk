//! Schlüssel des Registers laden, eingeben und entfernen (v0.1.7, bis v0.1.6
//! in der Hülle).
//!
//! Der Schlüsselbund des Systems steckt hinter [`Schluesselbund`]. Die Hülle
//! liefert den echten (unter macOS ohne iCloud), Tests eine Attrappe. Der
//! Kern hält den Schlüssel danach je Register-Ordner im Arbeitsspeicher
//! ([`crate::verschluesselung::hinterlegen`]).

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::verschluesselung as vs;
use crate::{Ergebnis, Fehler, Schluessel};

/// Zugriff auf den Schlüsselbund des Systems, ein Eintrag je Register-Ordner.
pub trait Schluesselbund: Send + Sync {
    /// Der Eintrag für `ordner`, `None`, wenn es keinen gibt.
    fn lesen(&self, ordner: &Path) -> Ergebnis<Option<String>>;
    /// Legt den Eintrag ab oder ersetzt ihn.
    fn speichern(&self, ordner: &Path, schluessel: &str) -> Ergebnis<()>;
    /// Entfernt den Eintrag. Kein Fehler, wenn es keinen gibt.
    fn entfernen(&self, ordner: &Path) -> Ergebnis<()>;
    /// Bleibt der Schlüssel über das Beenden hinaus gespeichert?
    fn dauerhaft(&self) -> bool;
}

/// Schlüssel eines Geräts: Schlüsselbund und die Ordner, für die er schon
/// gefragt wurde. Die Anwendung hält genau eine.
pub struct Schluesselverwaltung<B: Schluesselbund> {
    bund: B,
    /// Der Schlüsselbund wird je Ordner nur einmal gefragt: Unter macOS
    /// kann jede Anfrage einen Dialog auslösen.
    versucht: Mutex<Vec<PathBuf>>,
}

impl<B: Schluesselbund> Schluesselverwaltung<B> {
    pub const fn neu(bund: B) -> Self {
        Schluesselverwaltung { bund, versucht: Mutex::new(Vec::new()) }
    }

    pub fn bund(&self) -> &B {
        &self.bund
    }

    /// Holt den Schlüssel für `ordner` einmal aus dem Schlüsselbund und
    /// hinterlegt ihn (v0.1.0). Ohne Eintrag geschieht nichts, dann bleiben
    /// verschlüsselte Dateien unlesbar, bis der Schlüssel eingegeben wird.
    /// Liefert, ob jetzt ein Schlüssel hinterlegt ist.
    pub fn laden(&self, ordner: &Path) -> Ergebnis<bool> {
        if vs::hinterlegt(ordner) {
            return Ok(true);
        }
        {
            let mut versucht = super::ohne_gift(self.versucht.lock());
            if versucht.iter().any(|o| o == ordner) {
                return Ok(false);
            }
            versucht.push(ordner.to_path_buf());
        }
        match self.bund.lesen(ordner)? {
            Some(text) => {
                vs::hinterlegen(ordner, Schluessel::aus_text(&text)?);
                Ok(true)
            }
            None => Ok(false),
        }
    }

    /// Nimmt den Schlüssel entgegen: prüft das Format, bei einem
    /// verschlüsselten Register auch, ob er passt, legt ihn im Schlüsselbund
    /// ab und hinterlegt ihn. Ein falscher Schlüssel wird weder gespeichert
    /// noch hinterlegt. Scheitert nur das Speichern, gilt der Schlüssel bis
    /// zum Beenden. Auf Systemen ohne Schlüsselbund ist das kein Fehler.
    pub fn eingeben(&self, ordner: &Path, text: &str) -> Ergebnis<()> {
        let schluessel = Schluessel::aus_text(text)?;
        if vs::schluessel_pruefen(ordner, &schluessel)? == Some(false) {
            return Err(Fehler::SchluesselFalsch);
        }
        let gespeichert = self.bund.speichern(ordner, &schluessel.als_text());
        vs::hinterlegen(ordner, schluessel);
        if self.bund.dauerhaft() { gespeichert } else { Ok(()) }
    }

    /// Entfernt den Schlüssel von diesem Gerät: aus dem Schlüsselbund und
    /// aus dem Arbeitsspeicher. Das Register selbst bleibt unverändert.
    pub fn entfernen(&self, ordner: &Path) -> Ergebnis<()> {
        self.bund.entfernen(ordner)?;
        vs::vergessen(ordner);
        super::ohne_gift(self.versucht.lock()).retain(|o| o != ordner);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Register;
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicUsize, Ordering};

    const RICHTIG: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeef0";
    const FALSCH: &str = "ffeeddccbbaa99887766554433221100ffeeddccbbaa99887766554433221101";

    /// Schlüsselbund im Arbeitsspeicher.
    #[derive(Default)]
    struct Attrappe {
        eintraege: Mutex<HashMap<PathBuf, String>>,
        gelesen: AtomicUsize,
        speichern_scheitert: bool,
        fluechtig: bool,
    }

    impl Schluesselbund for Attrappe {
        fn lesen(&self, ordner: &Path) -> Ergebnis<Option<String>> {
            self.gelesen.fetch_add(1, Ordering::SeqCst);
            Ok(self.eintraege.lock().unwrap().get(ordner).cloned())
        }
        fn speichern(&self, ordner: &Path, schluessel: &str) -> Ergebnis<()> {
            if self.speichern_scheitert {
                return Err(Fehler::Schluesselbund("Schlüsselbund gesperrt".into()));
            }
            self.eintraege.lock().unwrap().insert(ordner.to_path_buf(), schluessel.to_string());
            Ok(())
        }
        fn entfernen(&self, ordner: &Path) -> Ergebnis<()> {
            self.eintraege.lock().unwrap().remove(ordner);
            Ok(())
        }
        fn dauerhaft(&self) -> bool {
            !self.fluechtig
        }
    }

    fn eintrag(v: &Schluesselverwaltung<Attrappe>, ordner: &Path) -> Option<String> {
        v.bund().eintraege.lock().unwrap().get(ordner).cloned()
    }

    #[test]
    fn laden_ohne_eintrag_fragt_nur_einmal() {
        let tmp = tempfile::tempdir().unwrap();
        let v = Schluesselverwaltung::neu(Attrappe::default());
        assert!(!v.laden(tmp.path()).unwrap());
        assert!(!v.laden(tmp.path()).unwrap());
        assert_eq!(v.bund().gelesen.load(Ordering::SeqCst), 1);
        assert!(!vs::hinterlegt(tmp.path()));
    }

    #[test]
    fn laden_hinterlegt_den_eintrag() {
        let tmp = tempfile::tempdir().unwrap();
        let v = Schluesselverwaltung::neu(Attrappe::default());
        v.bund().eintraege.lock().unwrap().insert(tmp.path().to_path_buf(), RICHTIG.into());
        assert!(v.laden(tmp.path()).unwrap());
        assert!(vs::hinterlegt(tmp.path()));
        // Schon hinterlegt: kein zweites Lesen
        assert!(v.laden(tmp.path()).unwrap());
        assert_eq!(v.bund().gelesen.load(Ordering::SeqCst), 1);
        vs::vergessen(tmp.path());
    }

    #[test]
    fn laden_meldet_beschaedigten_eintrag() {
        let tmp = tempfile::tempdir().unwrap();
        let v = Schluesselverwaltung::neu(Attrappe::default());
        v.bund().eintraege.lock().unwrap().insert(tmp.path().to_path_buf(), "kaputt".into());
        assert!(matches!(v.laden(tmp.path()), Err(Fehler::SchluesselUngueltig(_))));
        assert!(!vs::hinterlegt(tmp.path()));
    }

    #[test]
    fn eingeben_lehnt_ungueltiges_format_ab() {
        let tmp = tempfile::tempdir().unwrap();
        let v = Schluesselverwaltung::neu(Attrappe::default());
        assert!(matches!(v.eingeben(tmp.path(), "abc"), Err(Fehler::SchluesselUngueltig(_))));
        assert_eq!(eintrag(&v, tmp.path()), None);
        assert!(!vs::hinterlegt(tmp.path()));
    }

    #[test]
    fn eingeben_speichert_und_hinterlegt() {
        let tmp = tempfile::tempdir().unwrap();
        let v = Schluesselverwaltung::neu(Attrappe::default());
        v.eingeben(tmp.path(), &RICHTIG.to_uppercase()).unwrap();
        assert_eq!(eintrag(&v, tmp.path()).as_deref(), Some(RICHTIG), "einheitlich klein geschrieben");
        assert!(vs::hinterlegt(tmp.path()));
        vs::vergessen(tmp.path());
    }

    #[test]
    fn falscher_schluessel_fuer_verschluesseltes_register() {
        let tmp = tempfile::tempdir().unwrap();
        let ordner = tmp.path().join("register");
        vs::hinterlegen(&ordner, Schluessel::aus_text(RICHTIG).unwrap());
        Register::anlegen(&ordner).unwrap();
        vs::vergessen(&ordner);
        let v = Schluesselverwaltung::neu(Attrappe::default());
        assert!(matches!(v.eingeben(&ordner, FALSCH), Err(Fehler::SchluesselFalsch)));
        assert_eq!(eintrag(&v, &ordner), None, "falscher Schlüssel nicht gespeichert");
        assert!(!vs::hinterlegt(&ordner));
        v.eingeben(&ordner, RICHTIG).unwrap();
        assert!(Register::oeffnen_lesend(&ordner).is_ok());
        vs::vergessen(&ordner);
    }

    #[test]
    fn gescheitertes_speichern() {
        let tmp = tempfile::tempdir().unwrap();
        let dauerhaft = Schluesselverwaltung::neu(Attrappe { speichern_scheitert: true, ..Default::default() });
        assert!(matches!(dauerhaft.eingeben(tmp.path(), RICHTIG), Err(Fehler::Schluesselbund(_))));
        assert!(vs::hinterlegt(tmp.path()), "gilt bis zum Beenden");
        vs::vergessen(tmp.path());

        let fluechtig =
            Schluesselverwaltung::neu(Attrappe { speichern_scheitert: true, fluechtig: true, ..Default::default() });
        assert!(fluechtig.eingeben(tmp.path(), RICHTIG).is_ok(), "ohne Schlüsselbund kein Fehler");
        assert!(vs::hinterlegt(tmp.path()));
        vs::vergessen(tmp.path());
    }

    #[test]
    fn entfernen_raeumt_bund_und_arbeitsspeicher() {
        let tmp = tempfile::tempdir().unwrap();
        let v = Schluesselverwaltung::neu(Attrappe::default());
        // Einmal gefragt, ohne Eintrag: Der Ordner steht im Merker
        assert!(!v.laden(tmp.path()).unwrap());
        v.eingeben(tmp.path(), RICHTIG).unwrap();
        v.entfernen(tmp.path()).unwrap();
        assert_eq!(eintrag(&v, tmp.path()), None);
        assert!(!vs::hinterlegt(tmp.path()));
        // Entfernen löscht den Merker: Der Schlüsselbund wird wieder gefragt
        assert!(!v.laden(tmp.path()).unwrap());
        assert_eq!(v.bund().gelesen.load(Ordering::SeqCst), 2);
    }
}
