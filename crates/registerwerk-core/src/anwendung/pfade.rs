//! Pfade aus Anfragen der Oberfläche (v0.1.7, bis v0.1.6 in der Hülle).
//!
//! Alles, was die Oberfläche als Pfad oder Adresse schickt, und alles, was
//! aus dem Register im Cloud-Ordner kommt, gilt als nicht vertrauenswürdig.
//! Der Ort auf diesem Gerät entsteht nur über [`Konfiguration::ort`], das
//! Pfade aus dem Ast hinaus ablehnt (v0.1.4).

use std::path::PathBuf;

use crate::dateibaum::relativ_normalisieren;
use crate::{Ergebnis, Fehler, Konfiguration};

/// Zerlegt den Pfad einer Adresse `vorschau://localhost/<datei>/<seite>` in
/// Datei und Seite. `None` für alles andere.
pub fn vorschau_adresse(pfad: &str) -> Option<(i64, u32)> {
    let teile: Vec<&str> = pfad.trim_matches('/').split('/').collect();
    match teile.as_slice() {
        [datei, seite] => datei.parse::<i64>().ok().zip(seite.parse::<u32>().ok()),
        _ => None,
    }
}

/// Ort eines Ordners aus dem Register (`Ast/…`) auf diesem Gerät, etwa um
/// ihn im Finder zu zeigen. Fehler, wenn es ihn hier nicht gibt oder der
/// Pfad aus dem Ast hinausführt.
pub fn ordner_ort(konfig: &Konfiguration, ordner: &str) -> Ergebnis<PathBuf> {
    let relativ = relativ_normalisieren(ordner);
    let pfad = konfig.ort(&relativ).unwrap_or_default();
    if !pfad.is_dir() {
        return Err(Fehler::OrdnerFehlt(pfad));
    }
    Ok(pfad)
}

/// Ort des Originals einer Datei aus dem Register auf diesem Gerät.
/// Unterscheidet einen Ast, den es hier nicht gibt, von einem Pfad, der aus
/// dem Ast hinausführt, und von einer fehlenden Datei.
pub fn original_ort(konfig: &Konfiguration, pfad: &str) -> Ergebnis<PathBuf> {
    let ast = Konfiguration::ast_von(pfad);
    if !konfig.aeste.contains_key(ast) {
        return Err(Fehler::AstFehlt(ast.to_string()));
    }
    let ort = konfig.ort(pfad).ok_or_else(|| Fehler::PfadUnzulaessig(pfad.to_string()))?;
    if !ort.exists() {
        return Err(Fehler::DateiFehlt(ort));
    }
    Ok(ort)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn konfig_mit_ast(ort: &std::path::Path) -> Konfiguration {
        let mut k = Konfiguration::default();
        k.aeste.insert("Archiv".into(), ort.to_path_buf());
        k
    }

    #[test]
    fn vorschau_adresse_zerlegt_datei_und_seite() {
        assert_eq!(vorschau_adresse("/12/3"), Some((12, 3)));
        assert_eq!(vorschau_adresse("12/0/"), Some((12, 0)));
    }

    #[test]
    fn vorschau_adresse_lehnt_anderes_ab() {
        for pfad in ["", "/", "/12", "/12/3/4", "/a/3", "/12/b", "/12/-1", "/../1", "/12/3?x=1", "/1e3/1"] {
            assert_eq!(vorschau_adresse(pfad), None, "{pfad}");
        }
    }

    #[test]
    fn ordner_ort_findet_ordner_im_ast() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("2020/Belege")).unwrap();
        let k = konfig_mit_ast(tmp.path());
        assert_eq!(ordner_ort(&k, "Archiv/2020/Belege").unwrap(), tmp.path().join("2020/Belege"));
        assert_eq!(ordner_ort(&k, "/Archiv\\2020/").unwrap(), tmp.path().join("2020"));
        assert_eq!(ordner_ort(&k, "Archiv").unwrap(), tmp.path());
    }

    #[test]
    fn ordner_ort_lehnt_pfade_aus_dem_ast_hinaus_ab() {
        let tmp = tempfile::tempdir().unwrap();
        let ast = tmp.path().join("ast");
        std::fs::create_dir_all(&ast).unwrap();
        std::fs::create_dir_all(tmp.path().join("daneben")).unwrap();
        let k = konfig_mit_ast(&ast);
        for pfad in ["Archiv/../daneben", "Archiv/x/../../daneben", "Fremd/x", ""] {
            assert!(matches!(ordner_ort(&k, pfad), Err(Fehler::OrdnerFehlt(_))), "{pfad}");
        }
    }

    #[test]
    fn ordner_ort_meldet_fehlenden_ordner_und_datei() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("a.pdf"), b"x").unwrap();
        let k = konfig_mit_ast(tmp.path());
        let fehler = ordner_ort(&k, "Archiv/gibt-es-nicht").unwrap_err();
        assert!(fehler.to_string().starts_with("Ordner nicht gefunden: "), "{fehler}");
        assert!(matches!(ordner_ort(&k, "Archiv/a.pdf"), Err(Fehler::OrdnerFehlt(_))));
    }

    #[test]
    fn original_ort_findet_datei() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("2020")).unwrap();
        std::fs::write(tmp.path().join("2020/a.pdf"), b"x").unwrap();
        let k = konfig_mit_ast(tmp.path());
        assert_eq!(original_ort(&k, "Archiv/2020/a.pdf").unwrap(), tmp.path().join("2020/a.pdf"));
    }

    #[test]
    fn original_ort_unterscheidet_die_fehler() {
        let tmp = tempfile::tempdir().unwrap();
        let k = konfig_mit_ast(tmp.path());
        assert!(matches!(original_ort(&k, "Fremd/a.pdf"), Err(Fehler::AstFehlt(a)) if a == "Fremd"));
        assert!(matches!(original_ort(&k, "Archiv/../a.pdf"), Err(Fehler::PfadUnzulaessig(_))));
        assert!(matches!(original_ort(&k, "Archiv/fehlt.pdf"), Err(Fehler::DateiFehlt(_))));
        let text = original_ort(&k, "Fremd/a.pdf").unwrap_err().to_string();
        assert_eq!(text, "Das Original liegt auf diesem Gerät nicht vor: Den Ast „Fremd“ gibt es hier nicht.");
    }
}
