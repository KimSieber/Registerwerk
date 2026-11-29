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
