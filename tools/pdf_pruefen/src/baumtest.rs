//! Messung des Dateibaums (v0.1.8): Wohin geht die Zeit der Prüfung?
//!
//! Liest nur Verzeichnisse und Metadaten der Ordner mit Regel, genau wie die
//! Prüfung der Anwendung. Öffnet keine Datei, lädt nichts aus der Cloud und
//! fasst das Register nicht an. Gelesen werden `config.local.toml` im
//! Arbeitsverzeichnis und `regeln.toml` im Ordner des Registers.
//!
//! 1. der Durchlauf des Kerns (`dateibaum::durchlaufen`), zweimal
//! 2. die Teile einzeln: nur Verzeichnisse, dazu Metadaten, dazu das
//!    Kennzeichen der Dropbox bei Dateien mit 0 Byte
//! 3. dasselbe auf mehreren Fäden
//!
//! Ausgegeben werden nur Zahlen und Zeiten, keine Pfade.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::Instant;

use registerwerk_core::dateibaum;
use registerwerk_core::konfiguration::{Konfiguration, DATEINAME};
use registerwerk_core::regeln::Regeln;

#[derive(Clone, Copy, PartialEq)]
enum Tiefe {
    /// nur `read_dir` und Art des Eintrags
    Verzeichnisse,
    /// dazu `lstat` je Datei
    Metadaten,
    /// dazu das Kennzeichen der Dropbox bei 0 Byte
    Kennzeichen,
}

#[derive(Default)]
struct Zaehler {
    ordner: AtomicU64,
    dateien: AtomicU64,
    leer: AtomicU64,
    kennzeichen: AtomicU64,
}

pub fn lauf() {
    let konfig = match Konfiguration::laden(Path::new(DATEINAME)) {
        Ok(k) => k,
        Err(e) => {
            eprintln!("{DATEINAME} im Arbeitsverzeichnis: {e}");
            std::process::exit(1);
        }
    };
    let Some(register) = konfig.register_ordner.clone() else {
        eprintln!("In {DATEINAME} steht kein register_ordner.");
        std::process::exit(1);
    };
    let regeln = match Regeln::laden(&register) {
        Ok(Some(r)) => r,
        Ok(None) => {
            eprintln!("Keine regeln.toml im Ordner des Registers.");
            std::process::exit(1);
        }
        Err(e) => {
            eprintln!("regeln.toml: {e}");
            std::process::exit(1);
        }
    };
    // Wurzeln mit ihren Unterordnern, an denen der Lauf endet
    let wurzeln: Vec<(PathBuf, Vec<PathBuf>)> = regeln
        .wurzeln()
        .filter_map(|(v, _)| {
            let ort = konfig.ort(v).filter(|o| o.is_dir())?;
            let ende = regeln
                .eintraege()
                .filter(|(a, _)| a.len() > v.len() && a.starts_with(v) && a.as_bytes()[v.len()] == b'/')
                .filter_map(|(a, _)| konfig.ort(a))
                .collect();
            Some((ort, ende))
        })
        .collect();
    let faeden = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    println!("Messung des Dateibaums: {} Ordner mit Regel, {} Kerne", wurzeln.len(), faeden);
    println!();

    for runde in 1..=2 {
        let t = Instant::now();
        let d = dateibaum::durchlaufen(&konfig, &regeln);
        let online = d.dateien.iter().filter(|e| e.nur_online).count();
        println!(
            "Kern, Runde {runde}:              {:>8.1} s   {} Dateien, {} Ordner, {} nur online",
            t.elapsed().as_secs_f64(),
            d.dateien.len(),
            d.ordner.len(),
            online
        );
    }
    println!();
    for (name, tiefe) in [
        ("nur Verzeichnisse", Tiefe::Verzeichnisse),
        ("dazu Metadaten", Tiefe::Metadaten),
        ("dazu Kennzeichen", Tiefe::Kennzeichen),
    ] {
        messen(&format!("1 Faden, {name}:"), &wurzeln, tiefe, 1);
    }
    println!();
    for n in [2, 4, 8, faeden.max(8) * 2] {
        messen(&format!("{n} Fäden, alles:"), &wurzeln, Tiefe::Kennzeichen, n);
    }
}

fn messen(name: &str, wurzeln: &[(PathBuf, Vec<PathBuf>)], tiefe: Tiefe, faeden: usize) {
    let z = Zaehler::default();
    let t = Instant::now();
    for (wurzel, ende) in wurzeln {
        parallel(wurzel, ende, tiefe, faeden, &z);
    }
    println!(
        "{name:<30} {:>8.1} s   {} Dateien, {} Ordner, {} mit 0 Byte, {} davon mit Kennzeichen",
        t.elapsed().as_secs_f64(),
        z.dateien.load(Ordering::Relaxed),
        z.ordner.load(Ordering::Relaxed),
        z.leer.load(Ordering::Relaxed),
        z.kennzeichen.load(Ordering::Relaxed)
    );
}

/// Arbeitsschlange über Ordner. Ein Faden ist der einfache Durchlauf.
fn parallel(wurzel: &Path, ende: &[PathBuf], tiefe: Tiefe, faeden: usize, z: &Zaehler) {
    struct Schlange {
        offen: Vec<PathBuf>,
        aktiv: usize,
    }
    let schlange = Mutex::new(Schlange { offen: vec![wurzel.to_path_buf()], aktiv: 0 });
    let signal = Condvar::new();
    std::thread::scope(|s| {
        for _ in 0..faeden {
            s.spawn(|| loop {
                let ordner = {
                    let mut q = schlange.lock().unwrap();
                    loop {
                        if let Some(o) = q.offen.pop() {
                            q.aktiv += 1;
                            break Some(o);
                        }
                        if q.aktiv == 0 {
                            break None;
                        }
                        q = signal.wait(q).unwrap();
                    }
                };
                let Some(ordner) = ordner else {
                    signal.notify_all();
                    return;
                };
                let neue = ordner_lesen(&ordner, ende, tiefe, z);
                let mut q = schlange.lock().unwrap();
                q.offen.extend(neue);
                q.aktiv -= 1;
                drop(q);
                signal.notify_all();
            });
        }
    });
}

fn ordner_lesen(ordner: &Path, ende: &[PathBuf], tiefe: Tiefe, z: &Zaehler) -> Vec<PathBuf> {
    let mut unter = Vec::new();
    let Ok(eintraege) = std::fs::read_dir(ordner) else { return unter };
    z.ordner.fetch_add(1, Ordering::Relaxed);
    for e in eintraege.flatten() {
        let name = e.file_name();
        if name.to_string_lossy().starts_with('.') {
            continue;
        }
        let Ok(typ) = e.file_type() else { continue };
        let pfad = e.path();
        if typ.is_dir() {
            if !ende.contains(&pfad) && !dateibaum::name_wie_bibliothek(&name.to_string_lossy()) {
                unter.push(pfad);
            }
        } else if typ.is_file() {
            z.dateien.fetch_add(1, Ordering::Relaxed);
            if tiefe == Tiefe::Verzeichnisse {
                continue;
            }
            let Ok(meta) = e.metadata() else { continue };
            if meta.len() == 0 {
                z.leer.fetch_add(1, Ordering::Relaxed);
                if tiefe == Tiefe::Kennzeichen && dateibaum::platzhalter(&pfad, &meta) {
                    z.kennzeichen.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
    }
    unter
}
