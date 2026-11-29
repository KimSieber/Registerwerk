//! Ordner aus dem Register entfernen (v0.1.7, bis v0.1.6 in der Hülle).

use std::path::Path;
use std::sync::atomic::AtomicBool;

use crate::dateibaum::relativ_normalisieren;
use crate::{regeln_laden, Ergebnis, Fehler, Konfiguration, Regeln, Register};

/// Die Regeln ohne die eines Ordners und seiner Unterordner. `ordner` ist
/// schon vereinheitlicht. Ein Ordner mit gleichem Anfang („Belege 2“ neben
/// „Belege“) bleibt.
pub fn regeln_ohne(regeln: &Regeln, ordner: &str) -> Ergebnis<Regeln> {
    let unter = format!("{ordner}/");
    let mut neu = Regeln::default();
    for (pfad, stufe) in regeln.eintraege() {
        if pfad != ordner && !pfad.starts_with(&unter) {
            neu.setzen(pfad, Some(stufe))?;
        }
    }
    Ok(neu)
}

/// Entfernt einen Ordner, den es nicht mehr gibt, aus dem Register: seinen
/// Bestand samt Unterordnern und seine Regeln. Danach wird der Suchindex
/// nachgeführt. Liefert die Zahl der entfernten Dateien. Der Aufrufer
/// belegt das Register vorher.
pub fn ordner_entfernen(konfig: &Konfiguration, register_ordner: &Path, ordner: &str) -> Ergebnis<u64> {
    let ordner = relativ_normalisieren(ordner);
    if ordner.is_empty() {
        return Err(Fehler::KeinOrdner);
    }
    let regeln = regeln_laden(konfig, register_ordner)?;
    regeln_ohne(&regeln, &ordner)?.speichern(register_ordner)?;
    let mut register = Register::oeffnen(register_ordner)?;
    let dateien = register.ordner_entfernen(&ordner)?;
    register.suche_aktualisieren(|_| {}, &AtomicBool::new(false))?;
    Ok(dateien)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Stufe;

    fn regeln(eintraege: &[(&str, Stufe)]) -> Regeln {
        let mut r = Regeln::default();
        for (pfad, stufe) in eintraege {
            r.setzen(pfad, Some(*stufe)).unwrap();
        }
        r
    }

    fn pfade(r: &Regeln) -> Vec<String> {
        r.eintraege().map(|(p, _)| p.to_string()).collect()
    }

    #[test]
    fn regeln_ohne_nimmt_ordner_und_unterordner_heraus() {
        let r = regeln(&[
            ("Archiv", Stufe::Voll),
            ("Archiv/Belege", Stufe::Voll),
            ("Archiv/Belege/2020", Stufe::Ausgeschlossen),
            ("Archiv/Belege 2", Stufe::Metadaten),
            ("Archiv/Belegexx", Stufe::Voll),
            ("Musik", Stufe::Metadaten),
        ]);
        let neu = regeln_ohne(&r, "Archiv/Belege").unwrap();
        assert_eq!(pfade(&neu), ["Archiv", "Archiv/Belege 2", "Archiv/Belegexx", "Musik"]);
        // Stufen bleiben erhalten
        assert!(neu.eintraege().any(|(p, s)| p == "Archiv/Belege 2" && s == Stufe::Metadaten));
    }

    #[test]
    fn regeln_ohne_ast_nimmt_alles_darunter() {
        let r = regeln(&[("Archiv", Stufe::Voll), ("Archiv/x", Stufe::Voll), ("Archiv2", Stufe::Voll)]);
        assert_eq!(pfade(&regeln_ohne(&r, "Archiv").unwrap()), ["Archiv2"]);
    }

    #[test]
    fn ordner_entfernen_ohne_ordner_ist_fehler() {
        let tmp = tempfile::tempdir().unwrap();
        for leer in ["", "/", "./"] {
            assert!(matches!(
                ordner_entfernen(&Konfiguration::default(), tmp.path(), leer),
                Err(Fehler::KeinOrdner)
            ));
        }
        assert!(!tmp.path().join(crate::regeln::DATEINAME).exists(), "nichts geschrieben");
    }

    #[test]
    fn ordner_entfernen_nimmt_bestand_und_regeln_heraus() {
        let tmp = tempfile::tempdir().unwrap();
        let ast = tmp.path().join("ast");
        let register = tmp.path().join("register");
        for datei in ["alt/a.txt", "alt/unter/b.txt", "bleibt/c.txt"] {
            let pfad = ast.join(datei);
            std::fs::create_dir_all(pfad.parent().unwrap()).unwrap();
            std::fs::write(pfad, b"Text").unwrap();
        }
        let mut konfig = Konfiguration::default();
        konfig.geraet = "Test".into();
        konfig.aeste.insert("A".into(), ast.clone());
        let r = regeln(&[("A", Stufe::Voll), ("A/alt/unter", Stufe::Voll)]);
        r.speichern(&register).unwrap();
        {
            let mut reg = Register::oeffnen(&register).unwrap();
            crate::dateibaum_einlesen(&konfig, &r, &mut reg, true).unwrap();
            assert_eq!(reg.stand().unwrap().dateien, 3);
        }
        // Mit überzähligen Trennern
        assert_eq!(ordner_entfernen(&konfig, &register, "/A/alt/").unwrap(), 2);
        let reg = Register::oeffnen_lesend(&register).unwrap();
        assert_eq!(reg.stand().unwrap().dateien, 1);
        let gespeichert = Regeln::laden(&register).unwrap().unwrap();
        assert_eq!(pfade(&gespeichert), ["A"]);
    }
}
