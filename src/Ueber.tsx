import { useEffect, useState } from "react";
import { commands, Ueber as UeberAngaben, UeberZiel } from "./api";
import { fehlertext } from "./fehler";
import icon from "../docs/icons/png-randlos/registerwerk_256.png";

/**
 * Dialog „Über Registerwerk“ (v0.1.9): Icon, Version, Copyright, Webseite, Kontakt, Quelltext und
 * Lizenz. Öffnet über das Logo links oben und unter macOS über das Programm-Menü.
 *
 * Verweise öffnet Rust im Browser bzw. im Mail-Programm (`ueber_oeffnen`). Ein normaler Link würde
 * das Fenster der Anwendung wegnavigieren.
 */
export default function Ueber({ schliessen }: { schliessen: () => void }) {
  const [angaben, setAngaben] = useState<UeberAngaben | null>(null);
  const [fehler, setFehler] = useState<string | null>(null);
  const [lizenzOffen, setLizenzOffen] = useState(false);

  useEffect(() => {
    commands.ueberInfo().then(setAngaben).catch((e) => setFehler(fehlertext(e)));
  }, []);

  useEffect(() => {
    const taste = (e: KeyboardEvent) => e.key === "Escape" && schliessen();
    window.addEventListener("keydown", taste);
    return () => window.removeEventListener("keydown", taste);
  }, [schliessen]);

  const oeffnen = (ziel: UeberZiel) => {
    setFehler(null);
    commands.ueberOeffnen(ziel).catch((e) => setFehler(fehlertext(e)));
  };

  return (
    <div className="ueber__grund" onMouseDown={(e) => e.target === e.currentTarget && schliessen()}>
      <div className="ueber" role="dialog" aria-modal="true" aria-labelledby="ueber-titel">
        <img className="ueber__icon" src={icon} alt="" width={96} height={96} />
        <h2 id="ueber-titel">Registerwerk</h2>
        {angaben && (
          <>
            <p className="ueber__version">Version {angaben.version}</p>
            <p className="leise ueber__satz">Durchsuchbares Register über ein Dokumentenarchiv</p>
            <p className="ueber__copyright">{angaben.copyright}</p>
            <dl className="ueber__angaben">
              <dt>Webseite</dt>
              <dd>
                <button className="ueber__verweis" onClick={() => oeffnen("webseite")}>
                  {angaben.webseite.replace(/^https?:\/\//, "").replace(/\/$/, "")}
                </button>
              </dd>
              <dt>E-Mail</dt>
              <dd>
                <button className="ueber__verweis" onClick={() => oeffnen("email")}>
                  {angaben.email}
                </button>
              </dd>
              <dt>Quelltext</dt>
              <dd>
                <button className="ueber__verweis" onClick={() => oeffnen("quelltext")}>
                  {angaben.quelltext.replace(/^https?:\/\//, "")}
                </button>
              </dd>
            </dl>
            <p className="ueber__lizenz">
              Open Source unter der MIT-Lizenz.{" "}
              <button className="ueber__verweis" onClick={() => setLizenzOffen((o) => !o)} aria-expanded={lizenzOffen}>
                {lizenzOffen ? "Lizenztext ausblenden" : "Lizenztext anzeigen"}
              </button>
            </p>
            {lizenzOffen && <pre className="ueber__lizenztext">{angaben.lizenz}</pre>}
            <p className="leise ueber__hinweis">
              Registerwerk verwendet Bibliotheken anderer Projekte, unter anderem Tauri, React, SQLCipher, PDFium,
              Tesseract und libavif.{" "}
              <button className="ueber__verweis" onClick={() => oeffnen("lizenzhinweise")}>
                Lizenzen der Bibliotheken
              </button>
            </p>
          </>
        )}
        {!angaben && !fehler && (
          <p className="leise">
            <span className="kreisel" />
          </p>
        )}
        {fehler && <p className="achtung">{fehler}</p>}
        <div className="ueber__knoepfe">
          <button className="knopf" onClick={schliessen} autoFocus>
            Schließen
          </button>
        </div>
      </div>
    </div>
  );
}
