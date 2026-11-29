//! Konfiguration dieses Geräts laden, anlegen und ändern (v0.1.7, bis v0.1.6
//! in der Hülle).
//!
//! Wo die Datei liegt, bestimmt die Hülle über [`crate::orte::konfiguration`]
//! und reicht es mit [`Umgebung`] herein. Hier geschieht, was beim Laden
//! einmalig zu erledigen ist: die Datei anlegen, den Gerätenamen eintragen
//! und eine Konfiguration aus der Zeit vor den Ästen umstellen.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;

use crate::konfiguration::DATEINAME;
use crate::{regeln_laden, umstellen_auf_aeste, Ergebnis, Fehler, Konfiguration, Register};

/// Schützt das Schreiben der Konfiguration und die einmalige Umstellung:
/// Die Oberfläche fragt beim Start mehrfach gleichzeitig an.
static SCHREIBEN: Mutex<()> = Mutex::new(());

/// Was die Hülle über das Gerät weiß.
pub struct Umgebung<'a> {
    /// Die gefundene Konfigurationsdatei, falls es eine gibt.
    pub datei: Option<PathBuf>,
    /// Konfigurationsordner der Anwendung. Dort entsteht eine neue Datei.
    pub konfig_ordner: Option<PathBuf>,
    /// Datenordner der Anwendung. Dort liegt das Register ohne eigene Angabe.
    pub daten_ordner: Option<PathBuf>,
    /// Name dieses Geräts, wie ihn das System nennt.
    pub geraetename: &'a dyn Fn() -> String,
    /// Wird vor jedem Zugriff auf einen Register-Ordner aufgerufen, damit
    /// der Schlüssel aus dem Schlüsselbund hinterlegt ist.
    pub schluessel_laden: &'a dyn Fn(&Path),
}

/// Ergebnis von [`laden`].
#[derive(Debug)]
pub struct Geladen {
    pub datei: PathBuf,
    pub konfig: Konfiguration,
    /// Die Umstellung auf Äste lief eben. Die Suche muss das Register neu öffnen.
    pub umgestellt: bool,
}

/// Eine Panik beim Schreiben lässt die Sperre vergiftet zurück. Die Datei
/// selbst wird nur in einem Schritt ersetzt, weiterarbeiten ist sicher.
fn sperren() -> std::sync::MutexGuard<'static, ()> {
    super::ohne_gift(SCHREIBEN.lock())
}

/// Ordner des Registers: aus der Konfiguration, sonst der Datenordner.
/// Ruft danach `schluessel_laden`.
pub fn register_ordner(umgebung: &Umgebung, konfig: &Konfiguration) -> Ergebnis<PathBuf> {
    let ordner = match &konfig.register_ordner {
        Some(ordner) => ordner.clone(),
        None => umgebung
            .daten_ordner
            .clone()
            .ok_or_else(|| Fehler::Konfiguration("Datenordner der Anwendung unbekannt".into()))?,
    };
    (umgebung.schluessel_laden)(&ordner);
    Ok(ordner)
}

/// Lädt die Konfiguration dieses Geräts. Gibt es noch keine, entsteht eine
/// leere im Konfigurationsordner. Einmalig erledigt: der Gerätename und die
/// Umstellung einer Konfiguration aus der Zeit vor den Ästen samt Regeln und
/// Register (`umstellen_auf_aeste`).
pub fn laden(umgebung: &Umgebung) -> Ergebnis<Geladen> {
    let datei = match &umgebung.datei {
        Some(datei) => datei.clone(),
        None => {
            let _sperre = sperren();
            let ordner = umgebung
                .konfig_ordner
                .clone()
                .ok_or_else(|| Fehler::Konfiguration("Konfigurationsordner der Anwendung unbekannt".into()))?;
            std::fs::create_dir_all(&ordner)?;
            let datei = ordner.join(DATEINAME);
            if !datei.is_file() {
                let mut neu = Konfiguration::default();
                neu.geraet = (umgebung.geraetename)();
                neu.speichern(&datei)?;
            }
            datei
        }
    };
    let konfig = Konfiguration::laden(&datei)?;
    if !konfig.ist_alt() && !konfig.geraet.trim().is_empty() {
        return Ok(Geladen { datei, konfig, umgestellt: false });
    }

    let _sperre = sperren();
    // Ein anderer Aufruf kann inzwischen fertig sein
    let mut konfig = Konfiguration::laden(&datei)?;
    if konfig.geraet.trim().is_empty() {
        konfig.geraet = (umgebung.geraetename)();
    }
    let umgestellt = konfig.ist_alt();
    if umgestellt {
        let ordner = register_ordner(umgebung, &konfig)?;
        if umstellen_auf_aeste(&konfig, &ordner)? {
            // Namen und Ordner stehen im Suchindex: einmal neu aufbauen
            let mut register = Register::oeffnen(&ordner)?;
            register.suche_aktualisieren(|_| {}, &AtomicBool::new(false))?;
        }
        // legt die Regeln aus der früheren Liste an, falls es noch keine gibt
        regeln_laden(&konfig, &ordner)?;
    }
    // Ab jetzt stehen nur noch Gerät und Äste in der Datei
    konfig.speichern(&datei)?;
    let konfig = Konfiguration::laden(&datei)?;
    Ok(Geladen { datei, konfig, umgestellt })
}

/// Ändert die Konfiguration dieses Geräts und schreibt sie. Liefert das
/// Ergebnis der Änderung. Schlägt sie fehl, bleibt die Datei unverändert.
pub fn aendern<T>(
    umgebung: &Umgebung,
    aenderung: impl FnOnce(&mut Konfiguration) -> Ergebnis<T>,
) -> Ergebnis<(Geladen, T)> {
    let geladen = laden(umgebung)?;
    let _sperre = sperren();
    let mut konfig = Konfiguration::laden(&geladen.datei)?;
    let ergebnis = aenderung(&mut konfig)?;
    konfig.speichern(&geladen.datei)?;
    Ok((Geladen { konfig, ..geladen }, ergebnis))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn name() -> String {
        "Testgerät".into()
    }

    fn ohne_schluessel(_: &Path) {}

    fn umgebung(basis: &Path) -> Umgebung<'static> {
        Umgebung {
            datei: None,
            konfig_ordner: Some(basis.join("konfig")),
            daten_ordner: Some(basis.join("daten")),
            geraetename: &name,
            schluessel_laden: &ohne_schluessel,
        }
    }

    #[test]
    fn legt_neue_konfiguration_mit_geraetenamen_an() {
        let tmp = tempfile::tempdir().unwrap();
        let g = laden(&umgebung(tmp.path())).unwrap();
        assert_eq!(g.datei, tmp.path().join("konfig").join(DATEINAME));
        assert_eq!(g.konfig.geraet, "Testgerät");
        assert!(!g.umgestellt);
        assert_eq!(Konfiguration::laden(&g.datei).unwrap().geraet, "Testgerät");
        // Ohne eigene Angabe liegt das Register im Datenordner
        assert_eq!(register_ordner(&umgebung(tmp.path()), &g.konfig).unwrap(), tmp.path().join("daten"));
    }

    #[test]
    fn vorhandene_konfiguration_bleibt_unberuehrt() {
        let tmp = tempfile::tempdir().unwrap();
        let datei = tmp.path().join("eigene.toml");
        std::fs::write(&datei, "geraet = \"Notebook\"\n").unwrap();
        let vorher = std::fs::metadata(&datei).unwrap().modified().unwrap();
        let u = Umgebung { datei: Some(datei.clone()), ..umgebung(tmp.path()) };
        let g = laden(&u).unwrap();
        assert_eq!(g.konfig.geraet, "Notebook");
        assert_eq!(std::fs::metadata(&datei).unwrap().modified().unwrap(), vorher);
        assert!(!tmp.path().join("konfig").exists(), "kein Konfigurationsordner angelegt");
    }

    #[test]
    fn traegt_fehlenden_geraetenamen_nach() {
        let tmp = tempfile::tempdir().unwrap();
        let datei = tmp.path().join(DATEINAME);
        std::fs::write(&datei, "geraet = \"  \"\n").unwrap();
        let u = Umgebung { datei: Some(datei.clone()), ..umgebung(tmp.path()) };
        assert_eq!(laden(&u).unwrap().konfig.geraet, "Testgerät");
        assert_eq!(Konfiguration::laden(&datei).unwrap().geraet, "Testgerät");
    }

    #[test]
    fn ohne_konfigurationsordner_ist_fehler() {
        let tmp = tempfile::tempdir().unwrap();
        let u = Umgebung { konfig_ordner: None, ..umgebung(tmp.path()) };
        assert!(matches!(laden(&u), Err(Fehler::Konfiguration(_))));
    }

    #[test]
    fn stellt_alte_konfiguration_auf_aeste_um() {
        let tmp = tempfile::tempdir().unwrap();
        let cloud = tmp.path().join("Dropbox");
        std::fs::create_dir_all(cloud.join("Archiv")).unwrap();
        let datei = tmp.path().join(DATEINAME);
        std::fs::write(
            &datei,
            format!("geraet = \"Alt\"\ncloud_ordner = {:?}\nverzeichnisse = [\"Archiv\"]\n", cloud.display().to_string()),
        )
        .unwrap();
        let geladen = AtomicUsize::new(0);
        let schluessel = |_: &Path| {
            geladen.fetch_add(1, Ordering::SeqCst);
        };
        let u = Umgebung { datei: Some(datei.clone()), schluessel_laden: &schluessel, ..umgebung(tmp.path()) };
        let g = laden(&u).unwrap();
        assert!(g.umgestellt);
        assert!(!g.konfig.ist_alt());
        assert_eq!(g.konfig.aeste.get("Dropbox"), Some(&cloud));
        assert!(geladen.load(Ordering::SeqCst) >= 1, "Schlüssel vor dem Zugriff auf das Register geladen");
        // Regeln mit dem Namen des Astes im Datenordner
        let regeln = crate::Regeln::laden(&tmp.path().join("daten")).unwrap().unwrap();
        assert_eq!(regeln.eintraege().map(|(p, _)| p.to_string()).collect::<Vec<_>>(), ["Dropbox/Archiv"]);
        // Die Datei hat das neue Format, ein zweites Laden stellt nichts mehr um
        let text = std::fs::read_to_string(&datei).unwrap();
        assert!(!text.contains("cloud_ordner") && !text.contains("verzeichnisse"), "{text}");
        assert!(!laden(&u).unwrap().umgestellt);
    }

    /// Umstellung mit einem Register aus der Zeit vor den Ästen: Pfade
    /// bekommen den Namen des Astes, der Suchindex wird neu aufgebaut.
    #[test]
    fn stellt_vorhandenes_register_auf_aeste_um() {
        use crate::{Regeln, Stufe};
        let tmp = tempfile::tempdir().unwrap();
        let cloud = tmp.path().join("Dropbox");
        std::fs::create_dir_all(cloud.join("Archiv")).unwrap();
        std::fs::write(cloud.join("Archiv/Rechnung.txt"), b"Text").unwrap();
        let daten = tmp.path().join("daten");
        // Stand von v0.0.6: Regeln und Pfade ohne Ast
        let mut regeln = Regeln::default();
        regeln.setzen("Archiv", Some(Stufe::Voll)).unwrap();
        regeln.speichern(&daten).unwrap();
        {
            let mut r = Register::oeffnen(&daten).unwrap();
            let mut ohne_ast = Konfiguration::mit_ast("Archiv", &cloud.join("Archiv"));
            ohne_ast.geraet = "Alt".into();
            crate::dateibaum_einlesen(&ohne_ast, &Regeln::voll(&["Archiv"]), &mut r, true).unwrap();
            r.sql_ausfuehren("DELETE FROM ordner_gesehen").unwrap();
        }
        let datei = tmp.path().join(DATEINAME);
        std::fs::write(
            &datei,
            format!("geraet = \"Alt\"\ncloud_ordner = {:?}\nverzeichnisse = [\"Archiv\"]\n", cloud.display().to_string()),
        )
        .unwrap();
        let u = Umgebung { datei: Some(datei), ..umgebung(tmp.path()) };
        assert!(laden(&u).unwrap().umgestellt);
        let r = Register::oeffnen_lesend(&daten).unwrap();
        assert_eq!(r.merkmal("pfade_mit_ast").unwrap().as_deref(), Some("Dropbox"));
        // Der Suchindex kennt den neuen Pfad
        let treffer = r.suchen(&crate::Anfrage { text: "Rechnung".into(), ..Default::default() }).unwrap();
        assert_eq!(treffer.treffer.iter().map(|t| t.pfad.as_str()).collect::<Vec<_>>(), ["Dropbox/Archiv/Rechnung.txt"]);
    }

    #[test]
    fn gleichzeitiges_laden_legt_eine_datei_an() {
        let tmp = tempfile::tempdir().unwrap();
        let basis = tmp.path().to_path_buf();
        let faeden: Vec<_> = (0..8)
            .map(|_| {
                let basis = basis.clone();
                std::thread::spawn(move || laden(&umgebung(&basis)).map(|g| g.konfig.geraet))
            })
            .collect();
        for f in faeden {
            assert_eq!(f.join().unwrap().unwrap(), "Testgerät");
        }
    }

    #[test]
    fn register_ordner_aus_konfiguration_oder_datenordner() {
        let tmp = tempfile::tempdir().unwrap();
        let gesehen = Mutex::new(Vec::new());
        let schluessel = |o: &Path| gesehen.lock().unwrap().push(o.to_path_buf());
        let u = Umgebung { schluessel_laden: &schluessel, ..umgebung(tmp.path()) };
        let mut k = Konfiguration::default();
        assert_eq!(register_ordner(&u, &k).unwrap(), tmp.path().join("daten"));
        k.register_ordner = Some(tmp.path().join("eigen"));
        assert_eq!(register_ordner(&u, &k).unwrap(), tmp.path().join("eigen"));
        assert_eq!(*gesehen.lock().unwrap(), [tmp.path().join("daten"), tmp.path().join("eigen")]);
        let ohne = Umgebung { daten_ordner: None, ..umgebung(tmp.path()) };
        assert!(register_ordner(&ohne, &Konfiguration::default()).is_err());
    }

    #[test]
    fn aendern_schreibt_nur_bei_erfolg() {
        let tmp = tempfile::tempdir().unwrap();
        let u = umgebung(tmp.path());
        let (g, name) = aendern(&u, |k| {
            k.aeste.insert("A".into(), PathBuf::from("/a"));
            Ok("A")
        })
        .unwrap();
        assert_eq!(name, "A");
        assert!(g.konfig.aeste.contains_key("A"));
        assert!(Konfiguration::laden(&g.datei).unwrap().aeste.contains_key("A"));
        let fehler: Ergebnis<_> = aendern(&u, |k| {
            k.aeste.clear();
            Err::<(), _>(Fehler::KeinOrdner)
        });
        assert!(fehler.is_err());
        assert!(Konfiguration::laden(&g.datei).unwrap().aeste.contains_key("A"), "unverändert");
    }
}
