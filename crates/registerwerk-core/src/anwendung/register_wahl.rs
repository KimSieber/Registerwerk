//! Einen anderen Ordner für das Register wählen (v0.1.7, bis v0.1.6 in der
//! Hülle).
//!
//! Liegt im gewählten Ordner noch kein Register, geschieht ohne Bestätigung
//! nichts: Die Oberfläche fragt erst nach, ob dort ein neues, leeres
//! entstehen soll. Ein vorhandenes Register bleibt unberührt.

use std::path::Path;

use super::kennzahlen::{register_info, RegisterInfo};
use super::konfig::{self, Umgebung};
use crate::{Ergebnis, Fehler, Register};

/// Wählt `ordner` als Register-Ordner dieses Geräts. Liefert die Kennzahlen
/// des Ordners vor der Wahl und ob er jetzt gilt. Der Aufrufer stellt
/// sicher, dass kein Vorgang läuft.
pub fn register_waehlen(
    umgebung: &Umgebung,
    ordner: &Path,
    bestaetigt: bool,
    schluessel_dauerhaft: bool,
) -> Ergebnis<(RegisterInfo, bool)> {
    // Vor allem anderen: Ein relativer Ordner ließe sich nicht speichern,
    // ein neues Register entstünde trotzdem (v0.1.10, Finding S3-c4bc3ace)
    if !ordner.is_absolute() {
        return Err(Fehler::Konfiguration("Der Ordner des Registers muss ein absoluter Pfad sein".into()));
    }
    if !ordner.is_dir() {
        return Err(Fehler::OrdnerFehlt(ordner.to_path_buf()));
    }
    let geladen = konfig::laden(umgebung)?;
    // Ein hinterlegter Schlüssel für diesen Ordner gilt schon für die
    // Kennzahlen und für eine neue Datei.
    (umgebung.schluessel_laden)(ordner);
    let info = register_info(&geladen.konfig, ordner, schluessel_dauerhaft)?;
    if !info.vorhanden && !bestaetigt {
        return Ok((info, false));
    }
    if !info.vorhanden {
        // Ohne register.db bricht die Prüfung ab (v0.1.3)
        Register::anlegen(ordner)?;
    }
    konfig::aendern(umgebung, |k| {
        k.register_ordner = Some(ordner.to_path_buf());
        Ok(())
    })?;
    Ok((info, true))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::register::DATEINAME;
    use crate::verschluesselung::{self as vs, Zustand};
    use crate::{Konfiguration, Schluessel};

    fn name() -> String {
        "Test".into()
    }

    fn nichts(_: &Path) {}

    fn umgebung(basis: &Path) -> Umgebung<'static> {
        Umgebung {
            datei: None,
            konfig_ordner: Some(basis.join("konfig")),
            daten_ordner: Some(basis.join("daten")),
            geraetename: &name,
            schluessel_laden: &nichts,
        }
    }

    fn gewaehlt(basis: &Path) -> Option<std::path::PathBuf> {
        Konfiguration::laden(&basis.join("konfig").join(crate::konfiguration::DATEINAME)).unwrap().register_ordner
    }

    #[test]
    fn fehlender_ordner_ist_fehler() {
        let tmp = tempfile::tempdir().unwrap();
        let fehlt = tmp.path().join("fehlt");
        assert!(matches!(register_waehlen(&umgebung(tmp.path()), &fehlt, true, true), Err(Fehler::OrdnerFehlt(_))));
    }

    /// Ein relativer Ordner wird abgelehnt, bevor etwas entsteht (v0.1.10,
    /// Finding S3-c4bc3ace). Bis dahin entstand dort eine register.db, und
    /// die Konfiguration ließ sich danach nicht mehr laden.
    #[test]
    fn relativer_ordner_ist_fehler() {
        let tmp = tempfile::tempdir().unwrap();
        let u = umgebung(tmp.path());
        let e = register_waehlen(&u, Path::new("relativ/register"), true, false).unwrap_err();
        assert!(matches!(e, Fehler::Konfiguration(m) if m.contains("absoluter Pfad")));
        assert!(!Path::new("relativ").exists());
        assert!(!tmp.path().join("konfig").exists());
    }

    #[test]
    fn leerer_ordner_erst_nach_bestaetigung() {
        let tmp = tempfile::tempdir().unwrap();
        let neu = tmp.path().join("neu");
        std::fs::create_dir_all(&neu).unwrap();
        let u = umgebung(tmp.path());

        let (info, gilt) = register_waehlen(&u, &neu, false, true).unwrap();
        assert!(!gilt && !info.vorhanden);
        assert!(!neu.join(DATEINAME).exists(), "ohne Bestätigung kein Register");
        assert_eq!(gewaehlt(tmp.path()), None);

        let (info, gilt) = register_waehlen(&u, &neu, true, true).unwrap();
        assert!(gilt && !info.vorhanden, "Kennzahlen von vor der Wahl");
        assert!(neu.join(DATEINAME).is_file());
        assert_eq!(gewaehlt(tmp.path()), Some(neu));
    }

    #[test]
    fn vorhandenes_register_ohne_rueckfrage_und_unveraendert() {
        let tmp = tempfile::tempdir().unwrap();
        let alt = tmp.path().join("alt");
        Register::anlegen(&alt).unwrap();
        let vorher = std::fs::read(alt.join(DATEINAME)).unwrap();
        let (info, gilt) = register_waehlen(&umgebung(tmp.path()), &alt, false, true).unwrap();
        assert!(gilt && info.vorhanden);
        assert_eq!(std::fs::read(alt.join(DATEINAME)).unwrap(), vorher);
        assert_eq!(gewaehlt(tmp.path()), Some(alt));
    }

    #[test]
    fn neues_register_mit_hinterlegtem_schluessel_ist_verschluesselt() {
        let tmp = tempfile::tempdir().unwrap();
        let neu = tmp.path().join("neu");
        std::fs::create_dir_all(&neu).unwrap();
        let schluessel = |o: &Path| {
            if !vs::hinterlegt(o) {
                vs::hinterlegen(
                    o,
                    Schluessel::aus_text("00112233445566778899aabbccddeeff00112233445566778899aabbccddeef0").unwrap(),
                );
            }
        };
        let u = Umgebung { schluessel_laden: &schluessel, ..umgebung(tmp.path()) };
        register_waehlen(&u, &neu, true, true).unwrap();
        assert_eq!(vs::stand(&neu).unwrap().index, Some(Zustand::Verschluesselt));
        vs::vergessen(&neu);
    }
}
