//! Ergebnis einer Prüfung als Grundlage für „Verarbeiten“ (v0.1.8).
//!
//! Bis v0.1.7 las „Verarbeiten“ den Dateibaum zuerst noch einmal. Das kostete
//! Zeit und entfernte alles, was in diesem Moment fehlte, auch Dateien, die
//! erst nach der Prüfung verschwunden waren und in keiner Liste standen.
//!
//! Seit v0.1.8 verarbeitet „Verarbeiten“ genau das, was die Prüfung gezeigt
//! hat und Kim bestätigt:
//!
//! - Die Prüfung behält ihren Durchlauf samt einer [`Kennung`] des Standes:
//!   Register-Datei, Gerät, Äste und Regeln, erhoben vor dem Durchlauf.
//! - Weicht die Kennung beim Verarbeiten ab, gilt die Prüfung nicht mehr, und
//!   der Dateibaum wird wie bisher neu gelesen.
//! - Sonst werden nur die Dateien des Deltas einzeln nachgesehen
//!   ([`Pruefstand::nachsehen`]): Was seither verschwunden ist, bleibt
//!   diesmal unberührt. Was sich geändert hat, wird mit dem neuen Stand
//!   verarbeitet. Eine zu entfernende Datei, die wieder da ist, bleibt.
//! - Dateien, die erst nach der Prüfung hinzukamen, zeigt die nächste Prüfung.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::SystemTime;

use crate::ablauf::{Art, Delta};
use crate::dateibaum::{self, Durchlauf};
use crate::register::{Grund, Register, DATEINAME};
use crate::{Ergebnis, Konfiguration, Regeln};

/// Stand, für den eine Prüfung gilt.
#[derive(Debug, Clone, PartialEq)]
struct Kennung {
    register: PathBuf,
    /// Größe und Änderungszeit von `register.db`. Jedes Schreiben ändert sie,
    /// auch ein Abgleich der Dropbox von einem anderen Gerät.
    datei: Option<(u64, Option<SystemTime>)>,
    /// Ein Journal neben dem Register heißt: Es wird gerade geschrieben.
    journal: bool,
    geraet: String,
    aeste: BTreeMap<String, PathBuf>,
    regeln: Regeln,
}

impl Kennung {
    fn erheben(konfig: &Konfiguration, regeln: &Regeln, register_ordner: &Path) -> Self {
        let datei = std::fs::metadata(register_ordner.join(DATEINAME)).ok().map(|m| (m.len(), m.modified().ok()));
        Kennung {
            register: register_ordner.to_path_buf(),
            datei,
            journal: register_ordner.join(format!("{DATEINAME}-journal")).exists(),
            geraet: konfig.geraet.clone(),
            aeste: konfig.aeste.clone(),
            regeln: regeln.clone(),
        }
    }
}

/// Eine Prüfung mit ihrem Durchlauf.
#[derive(Debug)]
pub struct Pruefstand {
    pub delta: Delta,
    durchlauf: Durchlauf,
    kennung: Kennung,
}

/// Prüft, was ansteht, und behält den Durchlauf für „Verarbeiten“. Ändert
/// nichts. Angehalten: `None`.
pub fn pruefen(
    konfig: &Konfiguration,
    regeln: &Regeln,
    register: &mut Register,
    register_ordner: &Path,
    abbrechen: &AtomicBool,
) -> Ergebnis<Option<Pruefstand>> {
    // Vor dem Durchlauf: Was danach geschrieben wird, macht die Prüfung ungültig
    let kennung = Kennung::erheben(konfig, regeln, register_ordner);
    let Some(durchlauf) = dateibaum::durchlaufen_abbrechbar(konfig, regeln, abbrechen) else {
        return Ok(None);
    };
    let delta = register.delta_pruefen(&durchlauf)?;
    Ok(Some(Pruefstand { delta, durchlauf, kennung }))
}

impl Pruefstand {
    /// Gilt die Prüfung noch? Nein, wenn seither ins Register geschrieben
    /// wurde, ein anderes Register gewählt ist oder sich Gerät, Äste oder
    /// Regeln geändert haben. Auch nicht, wenn die Prüfung nicht alle zu
    /// entfernenden Dateien kennt ([`crate::register::BETROFFEN_MAX`]): Dann
    /// ließen sich nicht alle nachsehen.
    pub fn gilt(&self, konfig: &Konfiguration, regeln: &Regeln, register_ordner: &Path) -> bool {
        let lauf = &self.delta.lauf;
        let alle_bekannt = self.delta.entfernen_dateien.len() as u64 >= lauf.entfernt + lauf.reduziert;
        alle_bekannt && self.kennung == Kennung::erheben(konfig, regeln, register_ordner)
    }

    /// Der Durchlauf der Prüfung, die Dateien des Deltas neu nachgesehen.
    /// Dazu die Pfade, die diesmal unberührt bleiben: Sie werden weder
    /// verarbeitet noch entfernt und stehen bei der nächsten Prüfung wieder an.
    ///
    /// - Neue, geänderte und offene Dateien: Fehlt die Datei jetzt, fällt sie
    ///   aus dem Durchlauf und bleibt unberührt. Sonst gelten Größe,
    ///   Änderungsdatum und „nur online“ von jetzt.
    /// - Zu entfernende Dateien, die fehlten: Ist die Datei wieder da, bleibt
    ///   sie. Entfernen nach den Regeln hängt nicht an der Datei.
    pub fn nachsehen(&self, konfig: &Konfiguration) -> (Durchlauf, Vec<String>) {
        let mut d = self.durchlauf.clone();
        let mut unberuehrt = Vec::new();
        let mut weg = std::collections::HashSet::new();
        let betroffen = self.delta.dateien.iter().chain(&self.delta.nur_namen_dateien);
        for datei in betroffen {
            // Der Durchlauf ist nach Pfad sortiert (dateibaum::durchlaufen)
            let Ok(i) = d.dateien.binary_search_by(|e| e.pfad.as_str().cmp(&datei.pfad)) else { continue };
            match konfig.ort(&datei.pfad).and_then(|ort| Some((std::fs::symlink_metadata(&ort).ok()?, ort))) {
                Some((meta, ort)) if meta.is_file() => {
                    let e = &mut d.dateien[i];
                    e.nur_online = dateibaum::platzhalter(&ort, &meta);
                    e.groesse = if e.nur_online { 0 } else { meta.len() };
                    e.geaendert = dateibaum::geaendert_von(&meta);
                }
                _ => {
                    weg.insert(i);
                    unberuehrt.push(datei.pfad.clone());
                }
            }
        }
        if !weg.is_empty() {
            let mut i = 0;
            d.dateien.retain(|_| {
                i += 1;
                !weg.contains(&(i - 1))
            });
        }
        for datei in &self.delta.entfernen_dateien {
            if datei.art == Art::Entfernen
                && datei.grund == Some(Grund::Fehlt)
                && konfig.ort(&datei.pfad).is_some_and(|ort| ort.symlink_metadata().is_ok_and(|m| m.is_file()))
            {
                unberuehrt.push(datei.pfad.clone());
            }
        }
        unberuehrt.sort();
        (d, unberuehrt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Stufe;
    use std::fs;

    /// Ast „A“ mit Regel Voll, Register daneben, eingelesen mit den Dateien
    /// `alt`. Danach liegen die Dateien `neu` dazu.
    fn aufbauen(basis: &Path, alt: &[&str], neu: &[&str]) -> (Konfiguration, Regeln, PathBuf, Register) {
        let ast = basis.join("ast");
        let schreiben = |datei: &str| {
            let p = ast.join(datei);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, b"Text").unwrap();
        };
        alt.iter().for_each(|d| schreiben(d));
        let mut konfig = Konfiguration::mit_ast("A", &ast);
        konfig.geraet = "Notebook".into();
        let mut regeln = Regeln::default();
        regeln.setzen("A", Some(Stufe::Voll)).unwrap();
        let ordner = basis.join("register");
        regeln.speichern(&ordner).unwrap();
        let mut r = Register::oeffnen(&ordner).unwrap();
        crate::dateibaum_einlesen(&konfig, &regeln, &mut r, true).unwrap();
        neu.iter().for_each(|d| schreiben(d));
        (konfig, regeln, ordner, r)
    }

    fn pruefen_fertig(k: &Konfiguration, g: &Regeln, o: &Path, r: &mut Register) -> Pruefstand {
        pruefen(k, g, r, o, &AtomicBool::new(false)).unwrap().unwrap()
    }

    #[test]
    fn angehalten_ohne_ergebnis() {
        let tmp = tempfile::tempdir().unwrap();
        let (k, g, o, mut r) = aufbauen(tmp.path(), &["x/a.txt"], &[]);
        assert!(pruefen(&k, &g, &mut r, &o, &AtomicBool::new(true)).unwrap().is_none());
    }

    #[test]
    fn gilt_bis_sich_der_stand_aendert() {
        let tmp = tempfile::tempdir().unwrap();
        let (k, g, o, mut r) = aufbauen(tmp.path(), &["x/a.txt"], &["x/b.txt"]);
        let p = pruefen_fertig(&k, &g, &o, &mut r);
        assert!(p.delta.dateien.iter().any(|d| d.pfad == "A/x/b.txt" && d.art == Art::Neu));
        assert!(p.gilt(&k, &g, &o));
        // andere Regeln
        let mut g2 = g.clone();
        g2.setzen("A/x", Some(Stufe::Metadaten)).unwrap();
        assert!(!p.gilt(&k, &g2, &o));
        // anderes Gerät, anderer Ast
        let mut k2 = k.clone();
        k2.geraet = "Mac mini".into();
        assert!(!p.gilt(&k2, &g, &o));
        let k3 = Konfiguration::mit_ast("A", &tmp.path().join("anderswo"));
        assert!(!p.gilt(&k3, &g, &o));
        // anderes Register
        assert!(!p.gilt(&k, &g, &tmp.path().join("anderes")));
        // ein Journal: Es wird gerade geschrieben
        fs::write(o.join("register.db-journal"), b"").unwrap();
        assert!(!p.gilt(&k, &g, &o));
        fs::remove_file(o.join("register.db-journal")).unwrap();
        assert!(p.gilt(&k, &g, &o));
        // ins Register geschrieben
        crate::dateibaum_einlesen(&k, &g, &mut r, true).unwrap();
        let jetzt = Kennung::erheben(&k, &g, &o);
        if jetzt.datei == p.kennung.datei {
            // Dateisysteme mit grober Zeit: Größe und Zeit können gleich bleiben
            eprintln!("Änderungszeit zu grob, Teil übersprungen");
        } else {
            assert!(!p.gilt(&k, &g, &o));
        }
    }

    #[test]
    fn gilt_nicht_ohne_alle_zu_entfernenden() {
        let tmp = tempfile::tempdir().unwrap();
        let (k, g, o, mut r) = aufbauen(tmp.path(), &["x/a.txt"], &[]);
        let mut p = pruefen_fertig(&k, &g, &o, &mut r);
        assert!(p.gilt(&k, &g, &o));
        p.delta.lauf.entfernt = 1;
        assert!(!p.gilt(&k, &g, &o), "ein Eintrag fehlt in der Liste");
    }

    #[test]
    fn sieht_das_delta_nach() {
        let tmp = tempfile::tempdir().unwrap();
        let alt = ["x/bleibt.txt", "x/geaendert.txt", "x/fehlt.txt", "x/kommt_wieder.txt", "x/fehlt_bald.txt"];
        let (k, g, o, mut r) = aufbauen(tmp.path(), &alt, &["x/neu.txt", "x/neu_weg.txt", "x/neu_anders.txt"]);
        let ast = tmp.path().join("ast/x");
        fs::write(ast.join("geaendert.txt"), b"anderer Text").unwrap();
        fs::remove_file(ast.join("fehlt.txt")).unwrap();
        fs::remove_file(ast.join("kommt_wieder.txt")).unwrap();
        let p = pruefen_fertig(&k, &g, &o, &mut r);
        let entfernen: Vec<&str> = p.delta.entfernen_dateien.iter().map(|d| d.pfad.as_str()).collect();
        assert_eq!(entfernen, ["A/x/fehlt.txt", "A/x/kommt_wieder.txt"]);

        // Nach der Prüfung
        fs::remove_file(ast.join("neu_weg.txt")).unwrap();
        fs::write(ast.join("neu_anders.txt"), b"viel laengerer Text").unwrap();
        fs::write(ast.join("kommt_wieder.txt"), b"Text").unwrap();
        fs::remove_file(ast.join("fehlt_bald.txt")).unwrap();
        fs::write(ast.join("spaeter.txt"), b"Text").unwrap();

        let (d, unberuehrt) = p.nachsehen(&k);
        // Alle Dateien sind noch ungelesen und stehen damit im Delta.
        // fehlt_bald.txt fehlt seit der Prüfung, kommt_wieder.txt ist wieder da
        assert_eq!(unberuehrt, ["A/x/fehlt_bald.txt", "A/x/kommt_wieder.txt", "A/x/neu_weg.txt"]);
        let pfade: Vec<&str> = d.dateien.iter().map(|e| e.pfad.as_str()).collect();
        // spaeter.txt kam nach der Prüfung, die nächste Prüfung zeigt sie
        assert_eq!(pfade, ["A/x/bleibt.txt", "A/x/geaendert.txt", "A/x/neu.txt", "A/x/neu_anders.txt"]);
        let anders = d.dateien.iter().find(|e| e.pfad == "A/x/neu_anders.txt").unwrap();
        assert_eq!(anders.groesse, 19, "Größe von jetzt");
        assert_eq!(d.gelesene_verzeichnisse, p.durchlauf.gelesene_verzeichnisse);
    }

    #[test]
    fn verarbeitet_was_die_pruefung_zeigte() {
        let tmp = tempfile::tempdir().unwrap();
        let (k, g, o, mut r) = aufbauen(tmp.path(), &["x/a.txt", "x/weg.txt", "x/wieder.txt"], &["x/neu.txt"]);
        let ast = tmp.path().join("ast/x");
        fs::remove_file(ast.join("weg.txt")).unwrap();
        fs::remove_file(ast.join("wieder.txt")).unwrap();
        let p = pruefen_fertig(&k, &g, &o, &mut r);
        // Nach der Prüfung: eine Datei kommt wieder, eine fehlt neu, eine ist neu
        fs::write(ast.join("wieder.txt"), b"Text").unwrap();
        fs::remove_file(ast.join("a.txt")).unwrap();
        fs::write(ast.join("spaeter.txt"), b"Text").unwrap();
        let (d, unberuehrt) = p.nachsehen(&k);
        let e = r.abgleichen_behalten(&d, &unberuehrt).unwrap();
        // behalten: a.txt (fehlt seit der Prüfung) und wieder.txt
        assert_eq!((e.neu, e.entfernt, e.behalten), (1, 1, 2));
        let pfade: Vec<String> = r
            .db
            .prepare("SELECT pfad FROM datei ORDER BY pfad")
            .unwrap()
            .query_map([], |z| z.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        // a.txt fehlt erst seit der Prüfung und bleibt, spaeter.txt kommt
        // mit der nächsten Prüfung
        assert_eq!(pfade, ["A/x/a.txt", "A/x/neu.txt", "A/x/wieder.txt"]);
    }
}
