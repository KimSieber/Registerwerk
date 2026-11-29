import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import {
  commands,
  AufteilErgebnis,
  Fortschritt,
  GEAENDERT,
  RegisterInfo,
  geaendertMelden,
  scheibenAufteilen,
} from "./api";
import { alsDauer, alsGroesse, alsZahl, alsZeitpunkt } from "./format";
import Verschluesselung from "./Verschluesselung";
import { useTaetigkeit } from "./taetigkeit";
import { fehlertext } from "./fehler";
import { feldhoehe } from "./fenster";

/**
 * Datenbank-Symbol rechts oben (v0.0.7), wie in Bilderwerk: zeigt, wo das Register liegt und wie groß
 * es ist, und lässt ein anderes wählen, etwa nachdem der Ordner verschoben wurde.
 */
export default function Registerinfo() {
  const [offen, setOffen] = useState(false);
  const [info, setInfo] = useState<RegisterInfo | null>(null);
  const [fehler, setFehler] = useState<string | null>(null);
  /** Gewählter Ordner ohne Register: erst nachfragen */
  const [leer, setLeer] = useState<RegisterInfo | null>(null);
  // Aufteilen zu großer Scheiben (v0.0.8)
  const [teilt, setTeilt] = useState(false);
  const [haelt, setHaelt] = useState(false);
  const [fortschritt, setFortschritt] = useState<Fortschritt | null>(null);
  const [geteilt, setGeteilt] = useState<AufteilErgebnis | null>(null);
  // Verschlüsseln (v0.1.0): Feld bleibt offen, solange es läuft
  const [verschluesselt, setVerschluesselt] = useState(false);
  const feld = useRef<HTMLDivElement>(null);
  useTaetigkeit(teilt ? "Teilt Scheiben auf" : verschluesselt ? "Verschlüsselt das Register" : null);

  const laden = useCallback(() => {
    commands.registerInfo()
      .then((i) => {
        setInfo(i);
        setFehler(null);
      })
      .catch((e) => setFehler(fehlertext(e)));
  }, []);

  useEffect(() => {
    laden();
    window.addEventListener(GEAENDERT, laden);
    return () => window.removeEventListener(GEAENDERT, laden);
  }, [laden]);

  // Klick daneben und Esc schließen
  useEffect(() => {
    if (!offen) return;
    laden();
    const klick = (e: MouseEvent) => {
      // Während des Aufteilens bleibt das Feld offen
      if (!teilt && !verschluesselt && feld.current && !feld.current.contains(e.target as Node)) setOffen(false);
    };
    const taste = (e: KeyboardEvent) => e.key === "Escape" && setOffen(false);
    window.addEventListener("mousedown", klick);
    window.addEventListener("keydown", taste);
    return () => {
      window.removeEventListener("mousedown", klick);
      window.removeEventListener("keydown", taste);
    };
  }, [offen, laden, teilt, verschluesselt]);

  // Das Feld reicht höchstens bis zum unteren Fensterrand und scrollt darin (v0.1.8)
  const dialog = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    if (!offen) return;
    const anpassen = () => {
      const d = dialog.current;
      if (d) d.style.maxHeight = `${feldhoehe(window.innerHeight, d.getBoundingClientRect().top)}px`;
    };
    anpassen();
    window.addEventListener("resize", anpassen);
    return () => window.removeEventListener("resize", anpassen);
  }, [offen]);

  const aufteilen = async () => {
    setTeilt(true);
    setHaelt(false);
    setFehler(null);
    setFortschritt(null);
    setGeteilt(null);
    try {
      setGeteilt(await scheibenAufteilen(setFortschritt));
    } catch (e) {
      setFehler(fehlertext(e));
    } finally {
      setTeilt(false);
      geaendertMelden();
    }
  };

  const uebernehmen = async (ordner: string, bestaetigt: boolean) => {
    setFehler(null);
    try {
      const [neu, gilt] = await commands.registerWaehlen(ordner, bestaetigt);
      if (gilt) {
        // Alle Ansichten lesen das neue Register
        window.location.reload();
      } else {
        setLeer(neu);
      }
    } catch (e) {
      setFehler(fehlertext(e));
    }
  };

  const waehlen = async () => {
    try {
      const ordner = await commands.ordnerWaehlen();
      if (ordner !== null) await uebernehmen(ordner, false);
    } catch (e) {
      setFehler(fehlertext(e));
    }
  };

  return (
    <div className="registerinfo" ref={feld}>
      <button
        className={`registerinfo__knopf ${offen ? "aktiv" : ""}`}
        onClick={() => setOffen((o) => !o)}
        title="Register: Ort, Größe, anderes Register wählen"
        aria-label="Register-Datenbank"
        aria-expanded={offen}
      >
        <svg viewBox="0 0 24 24" aria-hidden>
          <ellipse cx="12" cy="6" rx="7.5" ry="3" />
          <path d="M4.5 6v6c0 1.7 3.4 3 7.5 3s7.5-1.3 7.5-3V6" />
          <path d="M4.5 12v6c0 1.7 3.4 3 7.5 3s7.5-1.3 7.5-3v-6" />
        </svg>
        {info && <span>{alsZahl(info.dateien)}</span>}
      </button>
      {offen && (
        <div className="registerinfo__feld" role="dialog" aria-label="Register-Datenbank" ref={dialog}>
          <h3>Register</h3>
          {fehler && <p className="achtung">{fehler}</p>}
          {info && (
            <>
              <p className="pfad registerinfo__ort">{info.ordner}</p>
              {!info.gewaehlt && <p className="leise">Standard-Ort im Benutzerprofil dieses Geräts.</p>}
              {!info.vorhanden && <p className="achtung">In diesem Ordner liegt noch kein Register.</p>}
              {!info.schluessel_fehler && (
              <dl className="registerinfo__zahlen">
                <dt>Dokumente</dt>
                <dd>{alsZahl(info.dateien)}</dd>
                <dt>Seiten mit Text</dt>
                <dd>{alsZahl(info.seiten)}</dd>
                <dt>Vorschauen</dt>
                <dd>{alsZahl(info.vorschauen)}</dd>
                <dt>Größe</dt>
                <dd>
                  <b>{alsGroesse(info.index_bytes + info.scheiben_bytes)}</b>
                  <span className="leise">
                    {" "}
                    · Index {alsGroesse(info.index_bytes)} · Vorschauen {alsGroesse(info.scheiben_bytes)} in{" "}
                    {alsZahl(info.scheiben)} {info.scheiben === 1 ? "Scheibe" : "Scheiben"}
                  </span>
                </dd>
                <dt>Ordner-Regeln</dt>
                <dd>{alsZahl(info.regeln)}</dd>
                <dt>Geräte</dt>
                <dd>
                  {info.geraete.length === 0 && <span className="leise">noch kein Durchlauf</span>}
                  {info.geraete.map(([name, zuletzt]) => (
                    <div key={name}>
                      {name}
                      {name === info.geraet && <span className="leise"> (dieses Gerät)</span>}
                      {zuletzt !== null && <span className="leise"> · zuletzt {alsZeitpunkt(zuletzt)}</span>}
                    </div>
                  ))}
                </dd>
              </dl>
              )}
            </>
          )}
          {!info && !fehler && (
            <p className="leise">
              <span className="kreisel" /> Kennzahlen werden gelesen …
            </p>
          )}
          <Verschluesselung laeuft={setVerschluesselt} />
          {info && !info.schluessel_fehler && (info.aufteilen_noetig || teilt || geteilt) && (
            <div className="registerinfo__frage">
              {teilt ? (
                <>
                  <p>
                    <b>Scheiben werden aufgeteilt.</b>{" "}
                    {fortschritt
                      ? `${alsZahl(fortschritt.erledigt)} von ${alsZahl(fortschritt.gesamt)} Dokumenten`
                      : "Startet …"}
                    {fortschritt && <span className="leise"> · {fortschritt.datei}</span>}
                  </p>
                  <div className="fortschritt-balken">
                    <span
                      style={{
                        width: `${fortschritt && fortschritt.gesamt > 0 ? (fortschritt.erledigt / fortschritt.gesamt) * 100 : 0}%`,
                      }}
                    />
                  </div>
                  <div className="registerinfo__knoepfe">
                    <button
                      className="knopf knopf--leise"
                      disabled={haelt}
                      onClick={() => {
                        setHaelt(true);
                        void commands.inhalteAbbrechen();
                      }}
                    >
                      {haelt ? "Hält an …" : "Anhalten"}
                    </button>
                  </div>
                </>
              ) : (
                <>
                  {geteilt && (
                    <p>
                      {geteilt.abgebrochen ? "Angehalten" : "Fertig"} nach {alsDauer(geteilt.dauer_ms)}:{" "}
                      <b>{alsZahl(geteilt.bilder)} Vorschauen</b> ({alsGroesse(geteilt.bytes)}) in{" "}
                      {alsZahl(geteilt.neue_scheiben)} neue {geteilt.neue_scheiben === 1 ? "Scheibe" : "Scheiben"}{" "}
                      verschoben.
                    </p>
                  )}
                  {info.aufteilen_noetig && (
                    <>
                      <p>
                        {geteilt?.abgebrochen ? "Der Rest steht noch an. " : ""}
                        Eine Scheibe ist größer als {alsZahl(Math.round(info.scheibe_grenze / 1e6))} MB. Aufteilen lädt
                        die Vorschauen einmal neu in die Cloud. Vorher: Cloud fertig abgeglichen, Registerwerk auf keinem
                        anderen Gerät offen.
                      </p>
                      <div className="registerinfo__knoepfe">
                        <button className="knopf" onClick={() => void aufteilen()}>
                          {geteilt?.abgebrochen ? "Aufteilen fortsetzen" : "Scheiben aufteilen"}
                        </button>
                      </div>
                    </>
                  )}
                </>
              )}
            </div>
          )}
          {leer ? (
            <div className="registerinfo__frage">
              <p>
                In <span className="pfad">{leer.ordner}</span> liegt kein Register. Soll dort ein neues, leeres
                entstehen? Das bisherige bleibt an seinem Ort unverändert.
              </p>
              <div className="registerinfo__knoepfe">
                <button className="knopf knopf--leise" onClick={() => setLeer(null)}>
                  Abbrechen
                </button>
                <button className="knopf" onClick={() => void uebernehmen(leer.ordner, true)}>
                  Neues Register dort anlegen
                </button>
              </div>
            </div>
          ) : (
            <div className="registerinfo__knoepfe">
              <button className="knopf knopf--leise" onClick={() => commands.registerImFinder().catch((e) => setFehler(fehlertext(e)))}>
                Im Finder zeigen
              </button>
              <button className="knopf" onClick={() => void waehlen()}>
                Anderes Register wählen …
              </button>
            </div>
          )}
          <p className="leise registerinfo__hinweis">
            Verschieben: Registerwerk beenden, den ganzen Inhalt des Ordners im Finder verschieben (register.db, alle
            vorschau-….db, regeln.toml, textebene.log), dann hier den neuen Ordner wählen. Liegt das Register in
            einem Cloud-Ordner, darf es immer nur auf einem Gerät geöffnet sein, und die Cloud muss vor dem Wechsel
            fertig synchronisiert haben.
          </p>
        </div>
      )}
    </div>
  );
}
