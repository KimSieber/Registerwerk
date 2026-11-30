# Review profile

Einstellungen für das Code-Review mit dem Agenten CodeReview (V2.1), seit
v0.1.10. Namen und Dateiköpfe bleiben deutsch, Dateiköpfe ohne Autor und
Datum (Projektentscheidung v0.1.4, Konzept Abschnitt 16).

## Components

| Component | Path | Profile | Exposure today | Data classes |
|---|---|---|---|---|
| core | crates/ | library | linked into the desktop app, reads files from the cloud folder | highly sensitive personal documents |
| app | src/, src-tauri/ | desktop | single-user desktop application | highly sensitive personal documents |
| tools | tools/, scripts/ | cli-tool | developer machine only | document excerpts in target/ |

## Settings

| Key | Value |
|---|---|
| Output | docs/intern/reviews |
| Identifier language | German |
| File header fields | file, topic |
| Coverage report | target/pruefen/abdeckung.json |
| Production data | register.db and vorschau-*.db: productive encrypted register, about 345,000 entries |

## Accepted risks

| Finding ID | Reason | Accepted on | Review by |
|---|---|---|---|
| S7-818963ad | Encryption is the user's choice: a new register without a deposited key stays plaintext, the database view offers the conversion explicitly. A real case needs the user's own choice or write access to the cloud folder, where the originals lie unencrypted anyway | 2026-11-30 | — |
| A5-7739f783 | regeln.toml holds only folder names that are readable in the cloud folder anyway. A changed file cannot touch the originals; every resulting change is shown in the delta run (list with reason, deselectable, confirmation above 100 entries) before anything happens, and the register can be rebuilt from the files | 2026-11-30 | — |
