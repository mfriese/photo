<div align="center">
  <img src="assets/app-icon/photosuite.png" alt="PhotoSuite App-Icon" width="96">
  <h1>PhotoSuite</h1>
  <p><strong>Deine Fotos. Deine Ordner. Deine Erinnerungen.</strong></p>
  <p>Lokale Foto- und Videogalerie mit Audio-Diary und gesprochenen Fotokommentaren für macOS.</p>
</div>

PhotoSuite macht deine nach **Jahr und Monat** geordnete Sammlung durchsuchbar – ohne Cloud oder Konto. Originalmedien bleiben standardmäßig unverändert; Tags, Kommentare und Einstellungen liegen als lesbare YAML-Dateien in deiner Bibliothek.

**Status:** Umfangreicher Rust-Prototyp für macOS. Datenformate sind ab der [Basis vom 22.11.2026](docs/DATA_FORMATS.md) durch versionierte Referenzdateien abgesichert; frühere verworfene Prototypformate bleiben ausgeschlossen. Noch keine öffentlich signierte oder notarisierte Distribution, kein App-Store-Download oder Homebrew-Cask. Screenshots folgen später.

## Funktionen

- **Fotowand:** virtualisiertes Raster, fünf Vorschaugrößen, optional quadratischer Beschnitt, Jahres-/Monatsnavigation und Suche.
- **Fotos und Videos:** Großansicht mit Vollbildmodus (F), Blättern mit Pfeiltasten, EXIF-Ausrichtung, native Videowiedergabe und sechs Standbilder pro Video – ohne externes FFmpeg.
- **Bibliothekswechsel:** fünf zuletzt geöffnete andere Sammlungen direkt auf der Startseite öffnen – auch bei nicht verfügbarem Datenträger.
- **Audio-Diary:** gemeinsame Zeitachse mit Abschnitten proportional zur Aufnahmedauer, sofortiger Anzeige aus SQLite, geordnetem Hintergrundabgleich und fünf zeitlich passenden Fotos. Im Audioplayer öffnet **Transkripte** die aktuelle Auswahl als kopierbaren, chronologischen Text mit Datumsmarkern. Bei deaktiviertem Player-Button öffnet ein Dokument-Symbol in der Galerie dieselbe Transkriptansicht. **Als TXT exportieren …** speichert den gesamten angezeigten Text am gewählten Ort.
- **Gesprochene Kommentare:** direkt in der Großansicht oder im Aufnahmedialog zum Foto aufnehmen, bei Bildwechsel automatisch speichern und weiter aufnehmen, Mikrofon wählen, Pegel beobachten und vor dem Speichern vorhören.
- **Lokale Transkription:** Audio und Video automatisch mit Whisper verschriftlichen; Modell und Sprache appweit wählen, Verarbeitung startet automatisch; Die Queue zeigt pro Schritt eine Zeile mit Zähler, Status und Wiederholen rechts. Pro UTC-Tag aktualisiert die Tageswartung einen Bereich der geöffneten Bibliothek. Das sitzungsgebundene Ergebnislog filtert Status, Informationen, Fehler und Transkripte. Ergebnisse liegen in den Medien-YAMLs.
- **Tags und Filter:** mehrere Tags pro Datei, kombinierbare Tagfilter in der Seitenleiste und Tags bereits beim Import mit filterbarer Tagwolke und direkter Auswahl neu eingegebener Tags. Neue Zuordnungen erscheinen automatisch.
- **App Import:** Lokaler, verschlüsselter Import von Tagebuchaufnahmen und Fotokommentaren aus der PhotoSuite Companion-App. QR-Code im File-Menü öffnen; wiederholte Aufnahme-UUIDs werden bibliotheksweit erkannt. [App-Schnittstellenvertrag](docs/architecture/app-import-protocol.md).
- **Kontrollierter Import:** Testlauf und Import mit separater Ergebnistabelle, optionale bestätigte Quellenbereinigung nach erfolgreicher Kopie, datumsbasierte Namen mit gekennzeichnetem Dateisystem-Fallback, farbige Ergebnisse, optionale Fotoablage unter `Jahr/scans`, Kollisionsprüfung und separate Prüfung von Bildduplikaten.
- **Native Bedienung:** macOS-Menüs, Tastenkürzel und bibliotheksbezogene Einstellungen; die letzte Bibliothek wird beim Start wieder geöffnet. Langsame Datenträger erhalten einen Wartedialog mit Wiederholung, Abbruch und alternativer Bibliothekswahl.

Die Hörleiste folgt der Auswahl **Alles / Jahr / Monat**. Tagebucheinträge erscheinen zu ihrer Aufnahmezeit, Fotokommentare zur Zeit des zugehörigen Fotos. Im Player kannst du Tagebuch, Kommentare oder beides hören.

## Installieren und starten

Zum Bauen brauchst du **Rust/Cargo, Xcode Command Line Tools, CMake, Python 3, Make und ExifTool**. CMake und ExifTool lassen sich beispielsweise mit `brew install cmake exiftool` installieren. whisper-rs wird über Cargo geladen und statisch eingebunden; eine separate Whisper-Installation ist nicht nötig. Modelle werden erst nach Bestätigung in den Einstellungen heruntergeladen.

```sh
cargo fetch --locked
make install
```

Danach findest du **PhotoSuite.app unter Programme** (`/Applications`). Eine laufende PhotoSuite vor einem Update schließen. Das App-Bundle enthält ExifTool; Homebrew ist zur Laufzeit nicht erforderlich. Gebaut wird für die Architektur deines Macs.

| Befehl | Ergebnis |
| --- | --- |
| `make app` | App-Bundle unter `target/macos/` |
| `make pkg` | Doppelklick-Installer unter `target/macos/` |
| `make uninstall` | App entfernen; Bibliothek und Einstellungen bleiben erhalten |
| `cargo run --release` | Direkt aus dem Projekt starten |

Weitere Installationsmöglichkeiten stehen im [Benutzerhandbuch](docs/USER_GUIDE.md#macos-installation).

## Erste Schritte

1. **File → Open Library…** öffnet deine Sammlung. Der Pfad steht im Fenstertitel.
2. Links ein Jahr oder einen Monat wählen; **Edit → Find… (⌘F)** öffnet die Suche.
3. Ein Foto doppelklicken: **← / →** wechseln das Medium, **Escape** schließt die Großansicht. Bei Videos startet **Leertaste** die Wiedergabe.
4. **View** enthält Vorschaugröße und Beschnitt, **Edit → Tags…** die Tagverwaltung.
5. **File → Import…** importiert in die geöffnete Bibliothek, **File → Find Duplicates…** öffnet die separate Duplikatsuche; **PhotoSuite → Settings… (⌘,)** öffnet die Einstellungen.

Links stehen die im gewählten Zeitraum verfügbaren Tags alphabetisch untereinander. Mehrere ausgewählte Tags werden mit **UND** verknüpft: Ein Medium muss alle besitzen. Erneuter Klick wählt ab, **Reset** hebt den Filter auf. Ohne Auswahl bleiben auch ungetaggte Medien sichtbar. Im Raster wählt ein Klick, Cmd-Klick ergänzt die Auswahl und Shift-Klick markiert einen Bereich. Das Kontextmenü bearbeitet Tags für die gesamte Auswahl oder verschiebt sie nach Bestätigung in den macOS-Papierkorb. Erfolgreich entfernte Dateien verschwinden unmittelbar aus dem Raster, ohne die Bibliothek und ihre Filter neu zu laden. Außerdem lässt sich die angeklickte Datei im Finder zeigen. Für einzelne Fotos und Videos korrigiert **Datum korrigieren …** Datum und Uhrzeit. Die Korrektur steht im jeweiligen Medien-YAML. Standardmäßig bleiben Original und Ordner erhalten. Optional verschiebt „Datei auch verschieben und umbenennen“ das Medium nach Jahr/Monat und benennt es nach dem gewählten Zeitpunkt; eine Kollision blockiert den Vorgang ohne Ausweichnamen. Ansichten und zugehörige Audiokommentare verwenden das korrigierte Datum.

## Deine Dateien bleiben zugänglich

```text
Bibliothek/
├── 1980/09/img_19800916_035811.jpg
├── 2026/audio/diary/aud_20261114_120000.wav
├── 2026/audio/comments/com_20261114_130000.m4a
└── yaml/
    ├── settings.yaml
    ├── runtime.yaml
    ├── library.sqlite
    ├── 1980/09/img_19800916_035811.jpg.yaml
    └── 2026/11/com_20261114_130000.m4a.yaml
```

Dateibezogene YAMLs liegen einheitlich unter **`yaml/Jahr/Monat/<Dateiname.ext>.yaml`**. Sie enthalten Tags, Kommentarverweise und Transkripte. **SQLite ist ausschließlich ein neu aufbaubarer Index** für Tags, Kommentare, Aufträge und Audiolängen. Einstellungen und Betriebszustände bleiben lesbare YAMLs; es gibt keine Albumkennzeichnungen. Unter Settings → Datenbank lässt sich die Datenbank vollständig neu aufbauen. Bibliothekspfad und globale Whisper-Auswahl bleiben lokal in den macOS-Preferences; Modelle liegen im appweiten Application Support.

**Import kopiert und löscht keine Quelldateien.** Quellen können erst in einem getrennten, ausdrücklich bestätigten Schritt nach erneutem Bytevergleich in den Papierkorb verschoben werden. Auch Duplikatentfernung erfordert Bestätigung. Optionales Speichern manueller JPEG-Drehungen verändert EXIF im Original ohne Neukompression oder dauerhaftes Backup. Verwaltungs-YAMLs werden unabhängig vom Nur-Lesen-Modus der Medien gespeichert.

## Bekannte Grenzen

- **HEIC und Kamera-RAW fehlen derzeit.** Unterstützt sind JPEG, PNG, WebP, TIFF, GIF und BMP; Video-/Audioformate hängen von den macOS-Codecs ab.
- Die Anwendung ist noch nicht auf andere Betriebssysteme portiert. Umfassende Bildbearbeitung ist nicht enthalten.
- Audioabschnitte können während der Hintergrundprüfung ihre Breite ändern; lückenlose Übergänge sind nicht garantiert.
- Große Sammlungen werden schrittweise geladen. Cache-, Dateigrößen- und weitere Robustheitsgrenzen stehen im [Benutzerhandbuch](docs/USER_GUIDE.md) und in der [Architekturdokumentation](docs/ARCHITECTURE.md).

## Entwicklung

Die UI verwendet **Rust mit egui/eframe**, native Menüs kommen von **muda**, Audio und Video von macOS-Systemframeworks. Clean Architecture trennt Domäne, Anwendungsfälle und Adapter; das Theme ist zentral verwaltet.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
make check-architecture
make test-native
cargo build --workspace
```

- [Benutzerhandbuch](docs/USER_GUIDE.md)
- [Architekturübersicht](docs/ARCHITECTURE.md)
- [Designsystem](docs/DESIGN.md) und [Screenshot-Dokumentation](docs/screenshots/README.md)
- [Projektregeln](AGENTS.md)

**Lizenz:** [GNU GPL v3](LICENSE).

Unter **PhotoSuite → Settings… → Geodaten** lässt sich GeoNames cities500 für alle Bibliotheken herunterladen, prüfen und in eine lokale SQLite-Ortsdatenbank mit räumlichem Index importieren. Der Dialog zeigt ZIP-/Importstatus, Ortszahl, Speicherorte und Fortschritt und bietet einen erneuten Import an. Fotos mit erkannten GPS-Koordinaten zeigen einen anklickbaren Globus. Der eingeklappte **Orte**-Baum zeigt Länder, Regionen und Orte mit Medienzahlen. Mehrere Ortsauswahlen gelten per ODER, zusätzlich zu Tags und Zeitraum. Rechtsklick auf ein Land klappt bei Bedarf alle Ebenen auf oder zu. Rechtsklick → Ort anzeigen… funktioniert auch in der Großansicht. Die lokale Suche nennt den nächstgelegenen Ort; Geo-Ergebnisse bleiben ausschließlich im rekonstruierbaren SQLite-Cache. Die Hintergrundverarbeitung arbeitet nacheinander: Audiobestand und Dauern, fehlende Medienzuordnungen, Audio-Jahresblöcke, GPS/Orte und zuletzt Transkription. Das kompakte Verarbeitungspopup zeigt Fortschritt, Steuerung und getrennte Ansichten für Fehler und das filterbare Ergebnislog.

Bei gleichnamigen Dateien in unterschiedlichen Medienordnern bekommt eine kollidierende YAML einen stabilen `.path-…`-Zusatz. Vorhandene fremde Metadaten bleiben erhalten. Auch beim Start mit `cargo run --release` wird das PhotoSuite-Symbol im macOS-Dock verwendet.

Die Fotowand zeigt die neuesten Aufnahmen zuerst. Nach einer Datumskorrektur folgt die Ansicht bei Bedarf ins neue Jahr oder den neuen Monat; Tags und Orte bleiben zugeordnet und passende aktive Filter erhalten. Unter **Alles** bleibt die Gesamtansicht bestehen.

Dialoge öffnen zentriert. Ergebnis- und Hinweisdialoge mit OK lassen sich direkt mit Enter schließen. Ohne aktivierte Verschiebeoption ändern Datumskorrekturen nur die logische Einordnung. Die Datumsfelder lassen sich per Tastatur oder fein dosiert mit der Maus einstellen (ungefähr 20 Pixel pro Schritt).
