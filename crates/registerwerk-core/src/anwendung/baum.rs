//! Ordnerbaum des Reiters „Ordner“ (v0.1.7, bis v0.1.6 in der Hülle).
//!
//! Auf oberster Ebene stehen die Äste. Neben denen dieses Geräts erscheinen
//! auch Äste, die nur die Regeln oder das Register kennen: Ordner eines
//! anderen Geräts oder solche, die hier gerade fehlen. Jeder Eintrag trägt
//! die Zahlen aus dem Register.

use std::path::Path;

use serde::Serialize;

use crate::dateibaum::{relativ_normalisieren, unterordner, OrdnerEintrag};
use crate::{register, regeln_laden, Ergebnis, Konfiguration, Register};

/// Ein Ordner im Baum der Regeln.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct BaumEintrag {
    pub name: String,
    pub pfad: String,
    pub hat_unterordner: bool,
    pub bibliothek: bool,
    /// Dateien im Register in diesem Ordner samt Unterordnern.
    pub im_register: u64,
    /// Davon ausstehend und nur online.
    pub nur_online: u64,
    /// Nur bei Ästen: Ort auf diesem Gerät, wenn hier einer zugewiesen ist.
    pub ort: Option<String>,
    /// Nur bei Ästen: Den Ordner gibt es auf diesem Gerät nicht.
    pub fehlt: bool,
    /// Geräte, die den Ordner gesehen haben.
    pub geraete: Vec<String>,
}

/// Ergänzt die Äste dieses Geräts um weitere Namen aus Regeln und Register.
/// Diese gelten als fehlend. Doppelte und leere Namen fallen weg, sortiert
/// wird ohne Rücksicht auf Groß- und Kleinschreibung.
pub fn aeste_ergaenzen(mut liste: Vec<OrdnerEintrag>, mut weitere: Vec<String>) -> Vec<OrdnerEintrag> {
    weitere.sort();
    weitere.dedup();
    for name in weitere {
        if !name.is_empty() && !liste.iter().any(|e| e.name == name) {
            liste.push(OrdnerEintrag {
                pfad: name.clone(),
                name,
                hat_unterordner: false,
                bibliothek: false,
                ort: None,
                fehlt: true,
            });
        }
    }
    liste.sort_by_key(|e| e.name.to_lowercase());
    liste
}

/// Die direkten Unterordner eines Ordners (Pfad im Register, `Ast/…`) mit
/// den Zahlen aus dem Register. Der leere Pfad liefert die Äste. Öffnet das
/// Register nur lesend, ohne Register sind alle Zahlen null.
pub fn ordner_liste(konfig: &Konfiguration, register_ordner: &Path, ordner: &str) -> Ergebnis<Vec<BaumEintrag>> {
    let ordner = relativ_normalisieren(ordner);
    let mut liste = unterordner(konfig, &ordner)?;
    let r = if register_ordner.join(register::DATEINAME).is_file() {
        Some(Register::oeffnen_lesend(register_ordner)?)
    } else {
        None
    };
    if ordner.is_empty() {
        let mut weitere: Vec<String> = regeln_laden(konfig, register_ordner)?
            .eintraege()
            .map(|(pfad, _)| Konfiguration::ast_von(pfad).to_string())
            .collect();
        if let Some(r) = &r {
            weitere.extend(r.gesehene_aeste()?);
        }
        liste = aeste_ergaenzen(liste, weitere);
    }
    let pfade: Vec<String> = liste.iter().map(|e| e.pfad.clone()).collect();
    let n = pfade.len();
    let (zahlen, online, geraete) = match &r {
        Some(r) => (r.dateien_je_ordner(&pfade)?, r.nur_online_je_ordner(&pfade)?, r.geraete_je_ordner(&pfade)?),
        None => (vec![0; n], vec![0; n], vec![Vec::new(); n]),
    };
    Ok(liste
        .into_iter()
        .zip(zahlen.into_iter().zip(online).zip(geraete))
        .map(|(e, ((im_register, nur_online), geraete))| BaumEintrag {
            name: e.name,
            pfad: e.pfad,
            hat_unterordner: e.hat_unterordner,
            bibliothek: e.bibliothek,
            im_register,
            nur_online,
            ort: e.ort,
            fehlt: e.fehlt,
            geraete,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Regeln, Stufe};

    fn eintrag(name: &str) -> OrdnerEintrag {
        OrdnerEintrag {
            name: name.into(),
            pfad: name.into(),
            hat_unterordner: true,
            bibliothek: false,
            ort: Some(format!("/{name}")),
            fehlt: false,
        }
    }

    fn namen(liste: &[BaumEintrag]) -> Vec<(&str, bool)> {
        liste.iter().map(|e| (e.name.as_str(), e.fehlt)).collect()
    }

    #[test]
    fn ergaenzt_fehlende_aeste_sortiert_und_ohne_doppelte() {
        let liste = vec![eintrag("dropbox"), eintrag("Dokumente")];
        let weitere = vec!["Mac mini".into(), "".into(), "dropbox".into(), "Archiv".into(), "Mac mini".into()];
        let neu = aeste_ergaenzen(liste, weitere);
        let n: Vec<(&str, bool)> = neu.iter().map(|e| (e.name.as_str(), e.fehlt)).collect();
        assert_eq!(n, [("Archiv", true), ("Dokumente", false), ("dropbox", false), ("Mac mini", true)]);
        let fremd = neu.iter().find(|e| e.name == "Archiv").unwrap();
        assert_eq!((fremd.pfad.as_str(), fremd.ort.as_ref(), fremd.hat_unterordner), ("Archiv", None, false));
        assert!(neu.iter().find(|e| e.name == "dropbox").unwrap().ort.is_some(), "eigener Ast bleibt, wie er ist");
    }

    /// Ast „A“ mit zwei Dateien in „x“ und einer in „y“, eingelesen von
    /// Gerät „Notebook“. Dazu eine Regel für den Ast „Fremd“.
    fn aufbauen(basis: &Path) -> (Konfiguration, std::path::PathBuf) {
        let ast = basis.join("ast");
        for datei in ["x/a.txt", "x/b.txt", "y/c.txt"] {
            let p = ast.join(datei);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, b"Text").unwrap();
        }
        let mut konfig = Konfiguration::mit_ast("A", &ast);
        konfig.geraet = "Notebook".into();
        let register = basis.join("register");
        let mut regeln = Regeln::default();
        regeln.setzen("A", Some(Stufe::Voll)).unwrap();
        regeln.setzen("Fremd/Belege", Some(Stufe::Voll)).unwrap();
        regeln.speichern(&register).unwrap();
        let mut r = Register::oeffnen(&register).unwrap();
        crate::dateibaum_einlesen(&konfig, &regeln, &mut r, true).unwrap();
        (konfig, register)
    }

    #[test]
    fn aeste_ohne_register_mit_regeln() {
        let tmp = tempfile::tempdir().unwrap();
        let ast = tmp.path().join("ast");
        std::fs::create_dir_all(&ast).unwrap();
        let register = tmp.path().join("register");
        let mut regeln = Regeln::default();
        regeln.setzen("Fremd/x", Some(Stufe::Voll)).unwrap();
        regeln.speichern(&register).unwrap();
        let liste = ordner_liste(&Konfiguration::mit_ast("A", &ast), &register, "").unwrap();
        assert_eq!(namen(&liste), [("A", false), ("Fremd", true)]);
        assert!(liste.iter().all(|e| e.im_register == 0 && e.geraete.is_empty()));
        assert!(!register.join(register::DATEINAME).exists(), "kein Register angelegt");
    }

    #[test]
    fn aeste_mit_zahlen_und_geraeten() {
        let tmp = tempfile::tempdir().unwrap();
        let (konfig, register) = aufbauen(tmp.path());
        let liste = ordner_liste(&konfig, &register, "/").unwrap();
        assert_eq!(namen(&liste), [("A", false), ("Fremd", true)]);
        assert_eq!((liste[0].im_register, liste[1].im_register), (3, 0));
        assert_eq!(liste[0].geraete, ["Notebook"]);
    }

    #[test]
    fn anderes_geraet_sieht_den_ast_aus_dem_register() {
        let tmp = tempfile::tempdir().unwrap();
        let (_, register) = aufbauen(tmp.path());
        let mut mini = Konfiguration::default();
        mini.geraet = "Mac mini".into();
        let liste = ordner_liste(&mini, &register, "").unwrap();
        assert_eq!(namen(&liste), [("A", true), ("Fremd", true)]);
        assert_eq!(liste[0].im_register, 3);
        assert_eq!(liste[0].geraete, ["Notebook"]);
    }

    #[test]
    fn unterordner_mit_zahlen() {
        let tmp = tempfile::tempdir().unwrap();
        let (konfig, register) = aufbauen(tmp.path());
        let liste = ordner_liste(&konfig, &register, "A").unwrap();
        let zahlen: Vec<(&str, &str, u64)> = liste.iter().map(|e| (e.name.as_str(), e.pfad.as_str(), e.im_register)).collect();
        assert_eq!(zahlen, [("x", "A/x", 2), ("y", "A/y", 1)]);
    }
}
