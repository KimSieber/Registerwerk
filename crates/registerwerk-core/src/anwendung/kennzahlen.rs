//! Kennzahlen des Registers und Stand des Schlüssels für das Datenbank-Symbol
//! und die Sperre beim Start (v0.1.7, bis v0.1.6 in der Hülle).
//!
//! Beides liest nur. Fehlt der Schlüssel oder passt er nicht, ist das kein
//! Fehler, sondern eine Angabe für die Oberfläche: Sie zeigt dann die
//! Eingabe des Schlüssels.

use std::path::Path;

use serde::Serialize;

use crate::verschluesselung::{self as vs, VerschluesselungStand};
use crate::{register, Ergebnis, Fehler, Konfiguration, Regeln, Register};

/// Kennzahlen des Registers für das Datenbank-Symbol.
#[derive(Debug, Serialize, specta::Type)]
pub struct RegisterInfo {
    pub ordner: String,
    /// In diesem Ordner liegt ein Register.
    pub vorhanden: bool,
    /// Der Ordner steht in der Konfiguration. Sonst ist es der Datenordner
    /// der Anwendung im Benutzerprofil.
    pub gewaehlt: bool,
    pub index_bytes: u64,
    pub scheiben: u64,
    pub scheiben_bytes: u64,
    pub dateien: u64,
    pub seiten: u64,
    pub vorschauen: u64,
    /// Geräte mit dem Zeitpunkt ihres letzten Durchlaufs.
    pub geraete: Vec<(String, Option<i64>)>,
    pub geraet: String,
    pub regeln: usize,
    /// Größe, ab der eine Scheibe voll ist.
    pub scheibe_grenze: u64,
    /// Mindestens eine Scheibe liegt über der Grenze oder ein Aufteilen
    /// wurde angehalten.
    pub aufteilen_noetig: bool,
    /// Verschlüsselung der Dateien (v0.1.0).
    pub verschluesselung: VerschluesselungStand,
    /// Speichert dieses System den Schlüssel im Schlüsselbund?
    pub schluessel_dauerhaft: bool,
    /// Das Register ließ sich nicht öffnen: Schlüssel fehlt oder passt nicht.
    pub schluessel_fehler: Option<String>,
}

/// Stand der Verschlüsselung, schnell und ohne das Register auszuwerten
/// (v0.1.0): Dateiköpfe und, wenn die Index-Datenbank verschlüsselt ist,
/// eine Seite mit dem hinterlegten Schlüssel.
#[derive(Debug, Serialize, specta::Type)]
pub struct SchluesselStand {
    pub verschluesselung: VerschluesselungStand,
    pub schluessel_dauerhaft: bool,
    /// Das Register lässt sich nicht lesen: Schlüssel fehlt oder passt nicht.
    pub schluessel_fehler: Option<String>,
}

/// Fehler, die für die Oberfläche nur „Schlüssel eingeben“ bedeuten.
fn schluesselfehler(f: &Fehler) -> bool {
    matches!(f, Fehler::SchluesselFehlt | Fehler::SchluesselFalsch | Fehler::Unverschluesselt(_))
}

/// Kennzahlen des Registers in `ordner`. `schluessel_dauerhaft` sagt, ob
/// dieses System einen Schlüsselbund hat. Der Schlüssel muss vorher
/// hinterlegt sein, soweit es einen gibt.
pub fn register_info(konfig: &Konfiguration, ordner: &Path, schluessel_dauerhaft: bool) -> Ergebnis<RegisterInfo> {
    let mut info = RegisterInfo {
        ordner: ordner.display().to_string(),
        vorhanden: ordner.join(register::DATEINAME).is_file(),
        gewaehlt: konfig.register_ordner.is_some(),
        index_bytes: 0,
        scheiben: 0,
        scheiben_bytes: 0,
        dateien: 0,
        seiten: 0,
        vorschauen: 0,
        geraete: Vec::new(),
        geraet: konfig.geraet.clone(),
        regeln: 0,
        scheibe_grenze: register::SCHEIBE_GRENZE,
        aufteilen_noetig: false,
        verschluesselung: vs::stand(ordner)?,
        schluessel_dauerhaft,
        schluessel_fehler: None,
    };
    if let Ok(eintraege) = std::fs::read_dir(ordner) {
        for e in eintraege.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let bytes = e.metadata().map(|m| m.len()).unwrap_or(0);
            if name.starts_with("register.db") {
                info.index_bytes += bytes;
            } else if name.starts_with("vorschau-") && name.contains(".db") {
                info.scheiben_bytes += bytes;
                info.scheiben += name.ends_with(".db") as u64;
            }
        }
    }
    if info.vorhanden {
        let r = match Register::oeffnen_lesend(ordner) {
            Ok(r) => r,
            Err(f) if schluesselfehler(&f) => {
                info.schluessel_fehler = Some(f.to_string());
                return Ok(info);
            }
            Err(f) => return Err(f),
        };
        let stand = r.stand()?;
        info.dateien = stand.dateien;
        info.seiten = stand.inhalt.seiten;
        info.vorschauen = stand.vorschau.seiten;
        info.geraete = r.geraete()?;
        info.aufteilen_noetig = r.aufteilen_noetig()?;
    }
    if let Ok(Some(regeln)) = Regeln::laden(ordner) {
        info.regeln = regeln.eintraege().count();
    }
    Ok(info)
}

/// Stand des Schlüssels für das Register in `ordner`.
pub fn schluessel_stand(ordner: &Path, schluessel_dauerhaft: bool) -> Ergebnis<SchluesselStand> {
    let verschluesselung = vs::stand(ordner)?;
    let mut schluessel_fehler = None;
    if verschluesselung.index == Some(vs::Zustand::Verschluesselt) {
        schluessel_fehler = match vs::index_lesbar(ordner) {
            Ok(()) => None,
            Err(f @ (Fehler::SchluesselFehlt | Fehler::SchluesselFalsch)) => Some(f.to_string()),
            Err(f) => return Err(f),
        };
    }
    Ok(SchluesselStand { verschluesselung, schluessel_dauerhaft, schluessel_fehler })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Schluessel, Stufe};

    const SCHLUESSEL: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeef0";
    const ANDERER: &str = "ffeeddccbbaa99887766554433221100ffeeddccbbaa99887766554433221101";

    fn schluessel(text: &str) -> Schluessel {
        Schluessel::aus_text(text).unwrap()
    }

    /// Register mit zwei Dateien und einer Regel, gelesen von Gerät „Test“.
    fn register_mit_dateien(basis: &Path) -> (Konfiguration, std::path::PathBuf) {
        let ast = basis.join("ast");
        std::fs::create_dir_all(&ast).unwrap();
        std::fs::write(ast.join("a.txt"), b"eins").unwrap();
        std::fs::write(ast.join("b.txt"), b"zwei").unwrap();
        let mut konfig = Konfiguration::mit_ast("A", &ast);
        konfig.geraet = "Test".into();
        let ordner = basis.join("register");
        let mut regeln = Regeln::default();
        regeln.setzen("A", Some(Stufe::Voll)).unwrap();
        regeln.speichern(&ordner).unwrap();
        let mut r = Register::oeffnen(&ordner).unwrap();
        crate::dateibaum_einlesen(&konfig, &regeln, &mut r, true).unwrap();
        (konfig, ordner)
    }

    #[test]
    fn leerer_ordner_ohne_register() {
        let tmp = tempfile::tempdir().unwrap();
        let info = register_info(&Konfiguration::default(), tmp.path(), true).unwrap();
        assert!(!info.vorhanden && !info.gewaehlt);
        assert_eq!((info.index_bytes, info.scheiben, info.dateien, info.regeln), (0, 0, 0, 0));
        assert!(info.schluessel_dauerhaft);
        assert_eq!(info.schluessel_fehler, None);
        assert_eq!(info.scheibe_grenze, register::SCHEIBE_GRENZE);
    }

    #[test]
    fn nicht_vorhandener_ordner_ist_kein_fehler() {
        let tmp = tempfile::tempdir().unwrap();
        let info = register_info(&Konfiguration::default(), &tmp.path().join("fehlt"), false).unwrap();
        assert!(!info.vorhanden && !info.schluessel_dauerhaft);
    }

    #[test]
    fn zaehlt_register_scheiben_regeln_und_geraete() {
        let tmp = tempfile::tempdir().unwrap();
        let (mut konfig, ordner) = register_mit_dateien(tmp.path());
        konfig.register_ordner = Some(ordner.clone());
        std::fs::write(ordner.join("vorschau-0001.db"), vec![0u8; 100]).unwrap();
        std::fs::write(ordner.join("vorschau-0001.db-journal"), vec![0u8; 10]).unwrap();
        std::fs::write(ordner.join("register.db-journal"), vec![0u8; 7]).unwrap();
        let index = std::fs::metadata(ordner.join(register::DATEINAME)).unwrap().len();
        let info = register_info(&konfig, &ordner, true).unwrap();
        assert!(info.vorhanden && info.gewaehlt);
        assert_eq!(info.dateien, 2);
        assert_eq!(info.regeln, 1);
        assert_eq!(info.geraet, "Test");
        assert_eq!(info.geraete.iter().map(|(g, _)| g.as_str()).collect::<Vec<_>>(), ["Test"]);
        assert_eq!(info.index_bytes, index + 7);
        assert_eq!((info.scheiben, info.scheiben_bytes), (1, 110));
        assert_eq!(info.schluessel_fehler, None);
    }

    #[test]
    fn meldet_fehlenden_und_falschen_schluessel() {
        let tmp = tempfile::tempdir().unwrap();
        let ordner = tmp.path().join("register");
        vs::hinterlegen(&ordner, schluessel(SCHLUESSEL));
        Register::anlegen(&ordner).unwrap();
        let konfig = Konfiguration::default();
        assert_eq!(register_info(&konfig, &ordner, true).unwrap().schluessel_fehler, None);
        assert_eq!(schluessel_stand(&ordner, true).unwrap().schluessel_fehler, None);

        vs::vergessen(&ordner);
        let info = register_info(&konfig, &ordner, true).unwrap();
        assert_eq!(info.schluessel_fehler, Some(Fehler::SchluesselFehlt.to_string()));
        assert_eq!(info.dateien, 0, "ohne Schlüssel keine Zahlen");
        let stand = schluessel_stand(&ordner, false).unwrap();
        assert_eq!(stand.schluessel_fehler, Some(Fehler::SchluesselFehlt.to_string()));
        assert!(!stand.schluessel_dauerhaft);

        vs::hinterlegen(&ordner, schluessel(ANDERER));
        assert_eq!(register_info(&konfig, &ordner, true).unwrap().schluessel_fehler, Some(Fehler::SchluesselFalsch.to_string()));
        assert_eq!(schluessel_stand(&ordner, true).unwrap().schluessel_fehler, Some(Fehler::SchluesselFalsch.to_string()));
        vs::vergessen(&ordner);
    }

    #[test]
    fn unverschluesselte_datei_bei_hinterlegtem_schluessel() {
        let tmp = tempfile::tempdir().unwrap();
        let (konfig, ordner) = register_mit_dateien(tmp.path());
        vs::hinterlegen(&ordner, schluessel(SCHLUESSEL));
        let info = register_info(&konfig, &ordner, true).unwrap();
        assert!(info.schluessel_fehler.is_some_and(|f| f.contains("nicht verschlüsselt")));
        assert!(info.verschluesselung.gesperrt);
        // Der Schlüsselstand prüft nur ein verschlüsseltes Register
        let stand = schluessel_stand(&ordner, true).unwrap();
        assert_eq!(stand.schluessel_fehler, None);
        assert!(stand.verschluesselung.gesperrt);
        vs::vergessen(&ordner);
    }
}
