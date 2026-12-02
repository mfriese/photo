# PhotoSuite

Rust-Desktop-Prototyp mit egui/eframe, Fotowand, nativen Videovorschauen und nachvollziehbarem Import.

## macOS-Installation

Im Projektverzeichnis:

```sh
make install
```

Das baut eine optimierte Release-Version, bündelt die Ressourcen und installiert **`/Applications/PhotoSuite.app`**. Danach im Finder unter **Programme → PhotoSuite** starten oder ins Dock ziehen. Eine laufende installierte PhotoSuite muss vor dem Aktualisieren geschlossen werden. Falls die Berechtigung für `/Applications` fehlt, das unten beschriebene `.pkg` verwenden oder in den eigenen Programme-Ordner installieren:

```sh
python3 scripts/macos_app.py install --destination "$HOME/Applications"
```

Ein fertiges macOS-Installationspaket für Doppelklick erzeugen:

```sh
make pkg
```

Ergebnisse:

- `target/macos/PhotoSuite.app`: vollständiges, verschiebbares App-Bundle.
- `target/macos/PhotoSuite-0.1.0.pkg`: Installer mit Ziel `/Applications`.

Mit `make app` nur das App-Bundle bauen. Ein bereits gebautes Paket ohne erneuten Build installieren bzw. prüfen:

```sh
python3 scripts/macos_app.py install --app target/macos/PhotoSuite.app
python3 scripts/macos_app.py verify --app target/macos/PhotoSuite.app
```

`make uninstall` entfernt ausschließlich die erkannte PhotoSuite-App aus `/Applications`. Fotoquellen, Bibliotheken und Preferences bleiben erhalten.

### Paketinhalt und Voraussetzungen

```text
PhotoSuite.app/Contents/
  Info.plist
  MacOS/photosuite
  Resources/PhotoSuite.icns
  Resources/exiftool/exiftool
  Resources/exiftool/lib/
  Resources/Licenses/
  Resources/README.md
```

Die native Rust-Anwendung, ExifTool samt benötigten Perl-Modulen und Lizenzhinweise sind im Paket. Rust, Cargo, Python und Homebrew werden auf dem Zielrechner nicht zum Starten gebraucht. Verwendet werden macOS-Systemframeworks und das vorhandene `/usr/bin/perl`. Für die aktuelle lokale macOS-Installation ist dieser Interpreter geprüft. Das Paket enthält keine Homebrew-Dylib-Verweise und verlangt keinen Homebrew-PATH beim Finder-Start. Beschädigte oder fehlende gebündelte Helfer werden nicht still durch ein extern installiertes Programm ersetzt.

Zum **Bauen** benötigt werden Rust/Cargo, die Apple-Entwicklungswerkzeuge, Python 3, Make und eine vollständige ExifTool-Perl-Distribution (auf diesem Rechner bereits installiert). Python steuert nur Paketbau und Installation, gehört nicht zum Laufzeitpfad. Ohne lokale Cargo-Abhängigkeiten zuerst `cargo fetch --locked` ausführen; Paketbau selbst arbeitet offline. Das Paket wird für die Architektur des Bau-Rechners erstellt, kein Universal-Binary.

Die lokale App erhält eine Ad-hoc-Signatur; der Installer ist nicht Developer-ID-signiert/notarisiert. Für öffentliche Verteilung wären ein entsprechendes Apple-Zertifikat und Notarisierung separat einzurichten. Die Installation ersetzt nur Pakete mit der erwarteten App-Kennung; bei einem Fehler während des Austauschs wird das vorherige Paket zurückgestellt.

## Entwicklung und Terminalversion

```sh
cargo run --release
cargo run --release -- /Pfad/zur/Sammlung
cargo install --path .
```

`cargo install` installiert bewusst nur den Terminal-Befehl; für die Finder-App **`make install`** verwenden. Im Entwicklungs-/Terminalbetrieb wird ExifTool im PATH benötigt. In der App werden die gebündelten Ressourcen relativ zum ausführbaren Programm gefunden; Preferences bleiben macOS-üblich außerhalb des App-Pakets unter `~/Library/Preferences`.

Für Videofunktionen werden direkt verlinkte AVFoundation-/AVKit-Systemframeworks verwendet, kein FFmpeg-Programm. Auf anderen Betriebssystemen sind native Videovorschau/-wiedergabe derzeit nicht verfügbar. Codecunterstützung richtet sich nach macOS. Fotoimport liest EXIF mit kamadak-exif, chrono prüft Daten und tempfile ermöglicht sichere Kopien.

## Betrachten

Mit **File → Open Library…** einen Ordner öffnen, Jahre aufklappen und ganze Jahre oder vorhandene Monate auswählen. **Edit → Find… (⌘F)** filtert Pfade/Dateinamen, **View → Videos Only** filtert Videos. Die Fotowand rendert nur sichtbare Zeilen. Fünf Vorschaugrößen unter **View → Thumbnail Size** nutzen die gesamte Breite; die letzte Zeile behält dieselbe Kachelgröße. „Quadratische Vorschau“ schaltet zwischen zentriertem Beschnitt und vollständigem Bild im Seitenverhältnis um. Die Jahresnavigation lässt sich ausblenden.

Ein Doppelklick öffnet die Großansicht; ein Klick wählt die Datei aus. Pfeiltasten wechseln Medien; Escape schließt sie. Videos zeigen ein Vorschaubild aus dem ersten verfügbaren Frame mit beachteter Track-Ausrichtung und maximal 640 × 640 Pixeln; Wiedergabe kann im eigenen nativen Player oder im Standardprogramm erfolgen. Unterstützte Bildformate: JPEG, PNG, WebP, TIFF, GIF, BMP. Erkannte Videos: MP4, MOV, M4V, MKV, AVI, WebM; Erkennung garantiert keinen verfügbaren Decoder.

## Import Schritt für Schritt

1. **File → Import…** öffnen, Eine Quelle wählen. Ziel ist immer die aktuell geöffnete Bibliothek; ohne geöffnete Bibliothek ist kein Import möglich. Quelle und Ziel dürfen sich nicht überschneiden.
2. **Prüflauf** zeigt ohne Schreibzugriffe die geplanten Dateinamen und Kollisionsentscheidungen.
3. **Import starten** prüft alles erneut und kopiert die Dateien. Im Ziel entstehen `Jahr/Monat/img_JJJJMMTT_HHMMSS.ext`, zum Beispiel `2008/09/img_20080916_035811.jpg`.

Der Import selbst verschiebt, benennt oder löscht keine Quellen; ein separat bestätigter Aufräumschritt kann geprüfte Quellen anschließend in den Papierkorb verschieben. EXIF `DateTimeOriginal` liefert das Fotodatum, unverändert in der dort gespeicherten Ortszeit; keine automatische Zeitzonenverschiebung. Videos verwenden `QuickTime:CreateDate`, ebenfalls ohne Zeitzonenänderung. Fehlende oder ungültige Aufnahmedaten verwenden beim Import einen ausdrücklich gekennzeichneten Fallback auf das ältere gültige Dateierstellungs-/Inhaltsänderungsdatum. Fehlt auch dieses, wird ein Fehler gemeldet. Nicht unterstützte Medien werden nicht aufgenommen. Unlesbare Scan-Einträge stoppen den Lauf vor dem Kopieren.

Die Dateiendung bleibt dem Originalformat entsprechend erhalten (JPEG-Endung wird zu `.jpg`). Bei Fotokollisionen werden die Dateien bytegenau verglichen: identische Dateien werden übersprungen, unterschiedliche erhalten `_001`, `_002` usw. Auch die nummerierten Ziele werden auf Identität geprüft. Unterschiedliche Metadaten zählen als unterschiedlicher Dateiinhalt. Bei Videos genügt derselbe generierte Zielname als Duplikat, ohne Inhaltsvergleich.

Über „Alle Schritte anzeigen“ zeigt das Detailprotokoll Quelle, gelesene Metadaten, Zielpfade, Kollisionen, Kopierfortschritt in Bytes, Verifikation, endgültige Übernahme und Fehler. Es lässt sich in der gewählten kompakten oder ausführlichen Ansicht in die Zwischenablage kopieren; lange Zeilen zeigen Details per Mauszeiger. Dateifortschritt und Zusammenfassung bleiben sichtbar. **Abbrechen** beendet den Lauf; abgeschlossene Kopien bleiben erhalten. Temporäre Kopien werden bei regulärem Abbruch/Fehler entfernt. Kopien werden im Zielverzeichnis zunächst temporär geschrieben, synchronisiert und bytegenau geprüft, dann ohne Überschreiben vorhandener Dateien veröffentlicht. Parallel entstandene Kollisionen werden als Fehler gemeldet. Ein Prüflauf reserviert Namen nur im Arbeitsspeicher; tatsächliche Verzeichnisänderungen werden beim Import erneut berücksichtigt.

Nach dem Import wird die Zielbibliothek neu geladen. Der Import ist eine ausdrücklich gestartete Schreiboperation unabhängig vom EXIF-Schreibmodus. Das Importprotokoll gilt für die Sitzung; es gibt keinen dauerhaften Importkatalog. Einstellungen und Tastenkürzel werden dauerhaft gespeichert. Kein globales Rollback: bereits abgeschlossene Importe bleiben bei Fehlern erhalten.

## Bildausrichtung und Befehle

EXIF-Orientierung einschließlich Spiegelungen wird in beiden Ansichten automatisch berücksichtigt. Bearbeitungsbuttons und Tastenkürzel verwenden denselben Command-Dispatcher. Unter **Edit → Keyboard Shortcuts…** stehen Zuweisen und Entfernen zur Verfügung. Standard: Alt+L, Alt+R, Alt+Backspace. Kürzelkonflikte werden abgelehnt; während Texteingabe/Zuweisung oder laufendem Schreibjob werden keine Bearbeitungskürzel ausgeführt.

Standardmäßig gelten manuelle Drehungen nur für die Sitzung. **Einstellungen → Drehungen in JPEG speichern** schreibt neue manuelle Drehungen als EXIF-Orientierung ohne Pixelneukompression. Aktivieren allein oder bloßes Öffnen/Scannen ändert keine Dateien. ExifTool aktualisiert das Original ohne dauerhafte Backup-Datei (`-overwrite_original_in_place`), intern mit temporärer Arbeitsdatei. Vorhandene Backups werden nicht gelöscht. Andere Formate und symbolische Dateien werden abgelehnt. Bei Fehlern bleibt die Sitzungskorrektur erhalten; Erfolg invalidiert den Cache. „Zur EXIF-Ausrichtung“ verwirft Sitzungskorrekturen und macht gespeicherte Änderungen nicht rückgängig.

## Architektur

Cargo-Workspace mit durch den Compiler getrennten Schichten:

- `crates/domain` (`photosuite-domain`): unveränderliche Medienmodelle, validierte Aufnahmezeit, Importbenennung und Command-Regeln. Nur Standardbibliothek und chrono; keine Adapter oder UI.
- `crates/application` (`photosuite-application`): Lade-/Filter-/Import-Anwendungsfälle, `EditingSession`, strukturierte Importabschlüsse und technische Ports. Hängt nur von der Domänen-Crate ab.
- Desktop-Crate: `infrastructure`, `import_fs`, `video`, `native/video.m` implementieren Adapter; `presentation`, `import_ui`, `command_bindings`, `image_loader` übernehmen UI/Darstellung. `main` verdrahtet die konkreten Adapter einschließlich des Scan-Repositories für den Import.

Domäne und Anwendung verbieten unsicheren Rust-Code. Ein Rückgriff auf Desktop-Module ist aus diesen Crates nicht möglich. Buttonbeschriftungen liegen außerhalb der Domäne. Fachlogik wird zusätzlich mit In-Memory-Adaptern ohne GUI und Dateisystem getestet. Architekturentscheidungen und Grenzen: `ARCHITECTURE.md`.

HEIC/RAW, Zoom/Pan und ein persistenter Thumbnail-Cache fehlen weiterhin. Ein installierbares macOS-App-Bundle und ein .pkg-Installer sind vorhanden. Der Galeriecache ist auf 256 MiB RGBA-Daten und 1024 Einträge begrenzt; das vollständige Importprotokoll wächst mit dem Lauf; Bildladeaufträge verwenden zwei Worker mit einer Queue von höchstens 32 wartenden Aufträgen. Diese Betriebsgrenzen sind unabhängig von der Schichtentrennung.

## Prüfen

```sh
cargo test --workspace
cargo fmt --all --check
# Kern ohne Plattformadapter:
cargo test -p photosuite-domain -p photosuite-application
```

Integrationstests brauchen ExifTool, native Videotests auf macOS Zugriff auf System-Videodienste. Die kleine MP4-Testdatei liegt im Repository; FFmpeg war nur zu ihrer einmaligen Erzeugung nötig, nicht zum Testen oder zur Laufzeit. Tests prüfen u.a. Metadaten-/Datumsnamen, Kollisionen, Wiederholungen, unveränderte Quellen, Prüflauf ohne Schreibzugriff, Abbruch, Nichtüberschreiben und native MP4-Vorschauen. Projektregeln stehen in `AGENTS.md`.


## Einstellungen und macOS Preferences

**Einstellungen …** oder **⌘,** öffnet den gegliederten Optionsdialog. Darstellung, Startverhalten, Bildänderungen und Bedienung verwenden einheitliche Gruppen und Abstände. Ansicht und Filter bleiben als Schnellzugriff verfügbar; Tastenkürzel und Importdialog verwenden dasselbe Abstands- und Gruppenschema.

Alle dauerhaft unterstützten Einstellungen außer dem Bibliothekspfad werden direkt im Bibliotheks-Hauptverzeichnis gespeichert:

```yaml
# PhotoSuite – Einstellungen dieser Bibliothek
version: 1
preview_size: 2
square_previews: true
show_library: true
videos_only: false
write_exif: false
reopen_library: true
shortcuts: {}
```

Die Datei heißt **`yaml/settings.yaml`**. Vorschaugröße (0–4), Darstellung, Videofilter, EXIF-Schreibmodus, Startoption und Tastenkürzel gehören damit zur jeweiligen Sammlung. Angepasste Tastenkürzel werden als verschachtelte Key-Value-Einträge gespeichert; die App schreibt eine gut lesbare YAML-Datei. Manuelle Änderungen bei geschlossener App vornehmen: Kommentare/Formatierung können beim nächsten Speichern vereinheitlicht werden. Unbekannte Schlüssel oder Versionen, ungültige Typen sowie Dateien über 64 KiB werden gemeldet und nicht überschrieben. Die Datei enthält keinen absoluten Bibliothekspfad.

Nur die zuletzt gewählte Bibliothek bleibt lokal:

```text
~/Library/Preferences/de.photosuite.PhotoSuite.library.plist
```

Frühere Preferences-Dateien werden nicht gelesen oder migriert. Fehlt yaml/settings.yaml, gelten die Standardwerte. Einstellungen werden im Hintergrund über synchronisierte temporäre Dateien und Rename gespeichert, auch auf exFAT. Beim normalen Beenden werden ausstehende Schreibaufträge abgearbeitet. Ein Bibliothekswechsel erhält den letzten Stand der vorherigen Bibliothek; veraltete Ladeergebnisse werden verworfen.

Die Startoption „Letzte Bibliothek wieder öffnen“ wird aus der YAML-Datei der zuletzt gemerkten Bibliothek gelesen. Ein beim Start angegebener Pfad hat Vorrang. Ist die Bibliothek nicht verfügbar, bleibt der lokal gespeicherte Pfad erhalten und ein Fehler wird angezeigt. Ohne geladene Bibliothek gelten neue Anzeigeänderungen nur für die Sitzung. Bei schreibgeschützter Bibliothek bleiben Änderungen ebenfalls vorläufig und ein Speicherfehler erscheint in Fußzeile und Optionsdialog. Die Anwendung legt kein nicht vorhandenes Bibliotheksverzeichnis an. Defekte Einstellungen werden erhalten; zum Reparieren die Datei bei geschlossener App korrigieren oder bewusst umbenennen.

Diese Speicherung ändert nur Verwaltungsdaten, keine Fotos, Videos oder Audioaufnahmen. Manuelle ungespeicherte Bilddrehungen bleiben Sitzungskorrekturen. Schnittstellen, Routing und Hintergrundaufträge liegen in der Anwendungsschicht; YAML, Plist, Dateizugriffe und atomischer Austausch bleiben im äußeren Adapter. Änderungen in derselben noch wartenden Bibliothek werden zusammengefasst; unterschiedliche Bibliotheken behalten getrennte ausstehende Snapshots. Zeitgleiche Änderungen durch andere App-Instanzen/Editoren sind nicht über eine globale Sperre koordiniert.

Die Suche ist als kompaktes Feld direkt in die obere Buttonzeile integriert. Auf schmalen Fenstern bricht die Zeile um. Der aktive EXIF-Schreibmodus wird kontrastreich mit weißem Text auf dunklem Hintergrund als „EXIF speichern: an“ gekennzeichnet.

## Videoübersicht mit sechs Standbildern

Die Großansicht von Videos zeigt sechs Standbilder mit Zeitangaben. Es wird jeweils die Mitte eines von sechs gleich langen Zeitabschnitten angefordert, wodurch der exakte Video-Endpunkt vermieden wird. Angezeigt wird die tatsächliche Zeit des dekodierten Frames. Bei sehr kurzen oder bildarmen Clips können mehrere Stichproben dasselbe Videobild ergeben.

Die Ansicht verwendet drei Spalten bei breiten, zwei bei mittleren und eine bei schmalen Fenstern. Die Bilder werden nacheinander im Hintergrund geladen und einzeln angezeigt; Track-Ausrichtung und Seitenverhältnis bleiben erhalten. Fehler einzelner Frames werden separat dargestellt; „Vorschau laden“ wiederholt den Versuch. Die Wiedergabe bleibt über „Im Standardprogramm öffnen“ erreichbar. Die Übersicht hält maximal sechs Texturen für das aktuelle Video; beim Wechsel wird der alte Auftrag verworfen. Eine bereits laufende native Frame-Dekodierung kann noch zu Ende laufen.

Videodauer und Frame-Dekodierung kommen weiterhin aus macOS AVFoundation, ohne externe FFmpeg-Abhängigkeit. Der Anwendungsfall und die zeitliche Auswahl sind unabhängig von UI und Plattformadapter getestet. Eine zusätzliche Testdatei mit wechselndem Bildinhalt prüft sechs unterschiedliche Frames und korrekte Zeitreihenfolge.


## Video mit Leertaste abspielen

Ein Video in der Großansicht auswählen und **Leertaste** oder **„Video abspielen“** drücken. Ein eigenes PhotoSuite-Playerfenster nutzt AVFoundation mit den nativen AVKit-Steuerelementen (Ton, Zeitposition und Vollbild). Es startet automatisch; **Leertaste** pausiert bzw. setzt fort. **Escape** schließt das Fenster oder verlässt zunächst Vollbild. Beim Schließen oder Ersetzen eines Videos werden Wiedergabe und Medienzugriff beendet. Der Sechs-Bilder-Überblick bleibt verfügbar.

„Video abspielen“ steht im zentralen Befehlsdialog; das Tastenkürzel ist änderbar und wird mit den Preferences gespeichert. Bestehende Preferences erhalten beim Laden die Leertaste als Vorgabe für den neuen Befehl. Texteingaben und Einstellungsdialoge unterdrücken die PhotoSuite-Wiedergabekürzel. Nicht von macOS unterstützte Dateien/Codecs führen zu einer sichtbaren Fehlermeldung im Player. „Im Standardprogramm öffnen“ bleibt als weitere Option erhalten. Andere Plattformen melden, dass die native Wiedergabe nur unter macOS verfügbar ist. Kein externes FFmpeg erforderlich.

Der native automatisierte Wiedergabetest öffnet kurz ein Fenster und prüft tatsächlich fortschreitende Wiedergabe, Pause/Fortsetzen und Schließen inklusive Freigabe. Er wird zusätzlich zu `cargo test --workspace` bei Bedarf separat ausgeführt:

```sh
clang -fobjc-arc -Wno-deprecated-declarations tests/native_playback.m -framework AVFoundation -framework AVKit -framework AppKit -framework Foundation -framework CoreMedia -framework CoreGraphics -o /tmp/photosuite-playback-test
/tmp/photosuite-playback-test "$PWD/tests/fixtures/storyboard.mp4"
```


## Geführte Duplikatsuche für Kollisionsnamen

Die gewünschte Bibliothek öffnen und **File → Find Duplicates…** wählen und im separaten Dialog **Duplikatsuche starten** drücken. Eine Importquelle ist dafür nicht erforderlich. Geprüft werden Foto-Dateigruppen im selben Ordner mit dem Basisnamen `img_JJJJMMTT_HHMMSS` und beliebigen Anhängen dahinter, z. B. `_001`, `_abc`, `XYZ` oder ` (1)`. Groß-/Kleinschreibung und verschiedene Bildendungen sind berücksichtigt. Eine Gruppe muss mindestens zwei Varianten und mindestens einen Anhang enthalten; auch Gruppen ohne suffixfreies Original werden berücksichtigt. Videos sind ausgeschlossen. Unbekannte Namensschemata werden nicht geraten und nicht gruppiert.

Es wird **eine Gruppe vollständig verglichen**, und zwar jedes Dateipaar, auch Varianten untereinander. Danach wartet die Anwendung auf eine Entscheidung. Pixelidentische Teilgruppen erhalten jeweils eine Auswahl „Diese Datei behalten“; verschiedene oder unklar vergleichbare Bilder bleiben eigenständig. Vorschaubilder, Dateinamen und alle Paarvergleiche stehen zur Kontrolle bereit.

- **Alle behalten und weiter:** unverändert zur nächsten Gruppe wechseln.
- **Duplikate in Papierkorb & weiter:** nur die bestätigten pixelidentischen Varianten der ausgewählten Keeper in den macOS-Papierkorb verschieben. Vor jedem Verschieben erfolgt eine neue vollständige Pixelprüfung sowie Prüfung auf Änderungen. Kein endgültiges Löschen. Metadaten können abweichen; erhalten bleiben die Metadaten der gewählten Datei.
- **Abbrechen:** keine weitere Gruppe bearbeiten; bereits abgeschlossene Papierkorb-Aktionen bleiben über macOS wiederherstellbar. Ein bereits gestarteter Betriebssystemaufruf lässt sich nicht rückgängig abbrechen.

Nach einer Entscheidung geht es automatisch zur nächsten Gruppe. Teilfehler werden im kopierbaren Entscheidungsprotokoll festgehalten; betroffene Dateien bleiben erhalten. Die Importsteuerung bleibt während einer laufenden Duplikatprüfung gesperrt.

Der Vergleich verwendet die vorhandene Rust-Bibliothek **image**, keine Hashentscheidung und keine verkleinerten Vorschaubilder. JPEG- und statische PNG-Dateien werden vollständig dekodiert, nach EXIF-Orientierung ausgerichtet und in RGBA mit 16 Bit pro Kanal pixelgenau verglichen. Unterschiede bei ICC-/EXIF-Farbräumen, Farbtiefe und PNG-Farbmetadaten führen konservativ zu „nicht sicher“. JPEG-Neukompression, veränderte Auflösung oder auch nur geringe Pixelunterschiede werden nicht als exakte Duplikate freigegeben. Es erfolgt kein unscharfer Ähnlichkeitsabgleich.

Mehrbildformate, animierte PNGs, JPEGs mit MPF-Kennung, andere Bildformate, defekte Dateien und Bilder über 32 Megapixel bzw. Dateien über 256 MiB bleiben ohne automatische Freigabe erhalten. Die Anzeige erklärt den Grund. Diese Grenzen vermeiden, dass nur ein Einzelbild oder eine reduzierte Darstellung zum Entfernen einer Originaldatei führt. Große Gruppen brauchen wegen des vollständigen Paarvergleichs entsprechend Zeit; dekodiert werden jeweils höchstens zwei Bilder gleichzeitig im Prüfauftrag.

Gruppierungsregeln liegen in der Domäne, Vergleichsablauf und Entscheidungen in der Anwendung. Pixeldecoder und macOS-Papierkorb sind injizierte Infrastrukturadapter; die Importseite ist ausschließlich für Darstellung und Benutzerauswahl zuständig.


## Architekturpflege

Die gesamte Anwendung ist in `ARCHITECTURE.md` nach Bereichen geprüft; `AGENTS.md` schreibt diese Pflege für künftige Erweiterungen verbindlich vor. Fachliche Workflows bleiben in unabhängig testbaren Anwendungssitzungen. Die Duplikatprüfung nutzt `ReviewSession`; die Desktop-Ansichten sind nach Toolbar, Bibliothek, Wand und Viewer gegliedert. Native Video-, Player- und Dateisystemadapter sind getrennt.

Bildaufträge laufen über einen begrenzten Pool (zwei Decoder, 32 wartende Aufträge); veraltete Ergebnisse dürfen nach Neuladen keinen neueren Cacheeintrag überschreiben. Zusätzlich begrenzen 256 MiB RGBA-Daten und 1024 Einträge den Galeriecache; alte Texturen werden freigegeben. Die Großansicht verwendet höchstens 4096 Pixel. Temporäre Originaldekodierungen und Grafiktreiberressourcen sind zusätzlich zu berücksichtigen. Die Architekturprüfung dokumentiert diese und weitere verbleibende Betriebsgrenzen ausdrücklich.


Paketierungsprüfungen: `python3 -m unittest discover -s scripts -p 'test_*.py'` prüft Installation ausschließlich in temporären Verzeichnissen. `verify` kontrolliert Plist, Signatur, dynamische Abhängigkeiten und den gebündelten ExifTool-Aufruf mit minimalem System-PATH. `PhotoSuite.app/Contents/MacOS/photosuite --check-installation` prüft die Hilfsprogrammauflösung ohne Öffnen einer Bibliothek oder Schreiben von Preferences.


### App-Icon

Das Original liegt unter `assets/app-icon/photosuite.png`, inklusive Transparenz. Jeder App-Build erzeugt daraus automatisch das vollständige macOS-Iconset von 16 bis 1024 Pixeln und bindet `PhotoSuite.icns` über die Info.plist ein. Das `.pkg` übernimmt dieses App-Paket einschließlich Icon. Design und Generierungs-Prompt sind unter `assets/app-icon/README.md` dokumentiert.

Die Großansicht verwendet eine einheitliche Werkzeugleiste oberhalb des Bildinhalts: Navigation, Positionsanzeige und externes Öffnen oben, Bild-/Videoaktionen in einer zweiten Zeile. Alle Buttons bleiben einzeilig und die Leiste behält ihre Höhe. Auch das Neuladen der Videoübersicht befindet sich oberhalb des Rasters; darunter gibt es keine Aktionsbuttons.

Die aktive Bibliothek steht mit ihrem Pfad im Fenstertitel. Es gibt keinen zusätzlichen Kopfbereich. Die Fußzeile zeigt Modus, Status und gegebenenfalls Speicherfehler in einer einzigen Zeile; gekürzte Meldungen sind ebenfalls per Tooltip lesbar. „Bereit“ bedeutet, dass die Anwendung auf eine Aktion wartet; „Nur Lesen“ kennzeichnet das Betrachten ohne Änderungen an Originaldateien. Expliziter Import und aktiviertes EXIF-Speichern bleiben die beschriebenen Ausnahmen.

In der Großansicht stehen Navigation und Bild-/Videoaktionen in zwei Zeilen mit konstanter Höhe. Kein horizontaler Scroller; schmale Fenster kürzen Beschriftungen mit vollständigem Tooltip. Fotos sind horizontal zentriert.

Die optionale Detailansicht des Importprotokolls stellt jeden Schritt als eigenen Absatz dar, erhält Zeilenumbrüche und bricht lange Pfade passend zur Fensterbreite um. Die Standardansicht zeigt ein kompaktes Ergebnis pro Datei.

## Audio-Diary

Audio wird im bestehenden Import mitkopiert: `Jahr/audio/diary/aud_JJJJMMTT_HHMMSS.ext`. Beim Import bleiben Quellen unverändert; nur der separate bestätigte Aufräumschritt kann sie danach in den Papierkorb verschieben. Zum Anhören die Hörleiste neben der Seitenüberschrift oder deren Playerfenster verwenden. Der Jahresplayer enthält alle Aufnahmen des gewählten Audiobereichs chronologisch auf einer einzigen Hörleiste. Diese startet ausschließlich mit Dateinamen und zunächst gleichen vorläufigen Gewichten; nach der Prüfung sind die Abschnitte proportional zur echten Dauer. Der Schieber navigiert auch über Dateigrenzen hinweg; es wird keine Sammeldatei exportiert und keine Playlist dargestellt.

Eingebettete Aufnahmezeit vor Inhalts-/Containerdatum; ohne diese Daten zuerst den vollständigen Zeitstempel im Dateinamen (z. B. `2023-12-27_22-51-32`, mit `-`, `_` oder ohne Trenner; einschließlich aud-Importnamen), zuletzt das Dateisystem-Erstellungsdatum als gekennzeichneten Fallback verwenden. Datum und Quelle im Prüflauf kontrollieren. Bei Fotos/Videos bleiben die strikten bisherigen Regeln unverändert. Audio-Kollisionen werden bytegenau verglichen. Formatliste, Einschränkungen und genaue Priorität stehen in der aktuellen Repository-README.

Das Importprotokoll ist standardmäßig kompakt: ein Ergebnis pro Datei, vollständige Pfade und Datumsquelle im Tooltip. „Alle Schritte anzeigen“ öffnet das detaillierte, mehrzeilige Protokoll. „Protokoll kopieren“ kopiert jeweils die gewählte Ansicht.

Diary zeigt jetzt Kacheln statt einer Dateinamenliste. Die gewählte Vorschaugröße steuert 10/8/6/5/4 Spalten auf ausreichend breiten Fenstern. Unter dem Audiosymbol stehen Datum und Uhrzeit; vollständiger Dateiname und Datumsquelle erscheinen im Tooltip. Der Player zeigt das laufende Aufnahmedatum und die Aufnahmeuhrzeit, einschließlich des Fortschritts innerhalb der aktuellen Datei. Fehlende Bibliothekseinstellungen verwenden Standardwerte; frühere Preferences-Dateien bleiben unberührt. Importe in andere Ziele ändern die ausgewählte Fotobibliothek nicht mehr.

### Fotos zum Gehörten

Unter der Audioleiste erscheinen fünf Fotos aus der geöffneten Sammlung. Das größere mittlere liegt zeitlich am nächsten an der Aufnahmezeit beim Start, Clipwechsel oder letzten Sprung. Links stehen zwei frühere, rechts zwei spätere Nachbarn. Ohne Nachbar bleibt ein Platz leer. Die Auswahl folgt nicht jeder Sekunde. Nach einem Sprung wird kurz gewartet, damit Ziehen am Schieber keine Suchflut erzeugt.

Audio startet ohne vorgeschaltete Fotosuche. Erst während der Wiedergabe werden die Fotozeiten im Hintergrund gelesen und kleine Vorschauen nachgeladen. Die erste Suche kann bei großen Sammlungen dauern; danach wird der Index im geöffneten Player wiederverwendet. Fehlende oder defekte Fotos beeinträchtigen Audio nicht. Vollständige Foto-Dateinamen (insbesondere img-Importnamen) liefern zuerst den Zeitstempel, ohne die Bilddateien zu öffnen. Nur Namen ohne auswertbares Datum werden getrennt über EXIF ergänzt; das Dateisystemdatum wird dafür nie verwendet. Die Kacheln werden zentriert und unverzerrt beschnitten, damit keine zusätzlichen schwarzen Balken entstehen. Unter jedem Foto stehen sein Aufnahmedatum und seine Uhrzeit; Quelle und Pfad bleiben im Tooltip. Ein Klick auf ein geladenes Bild oder seine Beschriftung navigiert im Hintergrund zum gesamten Jahr dieses Fotos. Die Fotowand scrollt zum Bild und hebt es mit einem blauen Rahmen hervor; das Jahr wird in der Seitenleiste aufgeklappt. Such- und Videofilter werden dafür zurückgesetzt. Der Bildbetrachter bleibt geschlossen, der Audioplayer behält den Fokus und Audio läuft weiter. Bei einem Foto außerhalb der Jahresstruktur wird stattdessen die gesamte Sammlung angezeigt. Bibliotheksänderungen werden nach erneutem Öffnen des Players berücksichtigt. Es werden keine Fotos oder Cache-Dateien geschrieben.

### Schneller Start und Prüfzustände

Der Player öffnet ohne Größenabfragen aller Aufnahmen mit einer vorläufigen Leiste und lädt zuerst nur die gewählte Aufnahme. **Grau:** noch ungeprüft; Datum aus dem Dateinamen und zunächst gleiche Abschnittsbreiten; später erhalten ungeprüfte Abschnitte das mittlere Gewicht geprüfter Clips. **Blau:** Dauer und Datum geprüft, Breite nach Dauer korrigiert. **Rot:** Prüfung fehlgeschlagen; der Eintrag bleibt sichtbar und der Tooltip nennt den Fehler. Eine zusätzliche Fortschrittszeile benennt diese Zustände.

Erst während tatsächlicher Wiedergabe beginnt die gründliche Prüfung, Aufnahme für Aufnahme. Reihenfolge und Breiten dürfen sich ändern; die laufende Datei bleibt an ihrer lokalen Hörposition. Eingebettete Aufnahmezeiten haben bei der Prüfung wieder Vorrang vor Dateinamen. Bei korrigierter Aufnahmezeit werden auch die Kontextfotos aktualisiert. Abbrechen beendet die Prüfung, nicht die bereits laufende Wiedergabe; ungeprüfte Abschnitte bleiben vorläufig. Keine Datei wird verschoben oder umbenannt. Beim Dateiwechsel kann eine kurze Ladepause entstehen. Sekunden-Sprünge über mehrere noch ungeprüfte Clips sind zunächst nur näherungsweise möglich.

## Importquellen in den Papierkorb

1. Einen tatsächlichen Import abschließen oder abbrechen; abgeschlossene Dateiberichte bleiben verfügbar. Ein reiner Prüflauf genügt nicht.
2. **„Importquellen in den Papierkorb …“** anklicken. Der neue Dialog verwendet die gespeicherten Quell-/Zielpfade dieses Imports, auch wenn danach andere Ordner ausgewählt wurden.
3. Die Zeilen prüfen: „Freigegeben“ erfordert ein vorhandenes, vollständig byteidentisches Ziel. Fehlerhafte, nur geplante, fehlende oder abweichende Dateien bleiben erhalten. Lange Pfade sind im Tooltip vollständig lesbar.
4. **„… freigegebene Quellen in den Papierkorb“** ausdrücklich bestätigen oder abbrechen/schließen. Vor jedem Verschieben werden die Inhalte und die bei der Freigabe erfassten Dateistände erneut geprüft. Änderungen seit der Freigabe sperren die Quelle.
5. Ergebnisse kontrollieren. „Im Papierkorb“ bestätigt die Aktion; „Nicht verschoben“ nennt den Grund. Ein unklarer Status erfordert erneutes Prüfen von Quelle und Papierkorb. Bereits verschobene Quellen bleiben bei Abbruch im Papierkorb; keine Zieldatei wird gelöscht.

Es gibt keine automatische Quellenlöschung, keine endgültige Löschung als Ersatz bei Papierkorbfehlern und kein Entfernen ganzer Quellordner. Die Funktion ist auf den aktuellen Importlauf beschränkt; nach einem neuen Lauf bzw. Neustart gibt es noch kein dauerhaftes Aufräumarchiv.


### Import auf exFAT und eingeschränkten Dateisystemen
Importkopien werden zuerst als eindeutig benannte `.tmp`-Dateien im Zielordner geschrieben, synchronisiert und bytegenau geprüft. Unterstützt das Laufwerk die Veröffentlichung ohne Überschreiben nicht (z. B. exFAT), verwendet PhotoSuite automatisch eine kompatible Strategie: endgültigen Zielnamen exklusiv neu anlegen, geprüfte Daten hineinkopieren, synchronisieren und erneut vollständig mit der Quelle vergleichen. Vorhandene Dateien und symbolische Links werden nicht überschrieben; die Quelle bleibt unverändert. Das gilt für Fotos, Videos und Audio.

Der Ersatzweg benötigt zusätzliche Lese-/Schreibzeit und vorübergehend Platz für beide Kopien im Ziel. Bei regulärem Fehler oder Abbruch werden nur eigene unvollständige Dateien entfernt. Die endgültige Datei ist während dieses Ersatzwegs bereits sichtbar; bei Stromausfall oder erzwungenem Prozessende kann eine unvollständige Kopie zurückbleiben. Sie wird nicht als erfolgreicher Import protokolliert. Ein erneuter Import vergleicht Foto-/Audiokollisionen bytegenau; bei Videos gilt weiterhin die dokumentierte Namenskollisionsregel. Es gibt keine automatische Entfernung solcher Überreste.


### Dateinamen zuerst, Details später
Jahres-/Monatsansichten verwenden zuerst die vorhandene Ordnerstruktur und Endungen; die Diary-Kacheln zeigen sofort Datum und Uhrzeit aus vollständigen Dateinamen. Nur nicht auswertbare Namen werden im Hintergrund geprüft. MP4/MOV im Diary erscheinen zunächst als Audiokandidaten; die tatsächlichen Tracks werden später geprüft. Der Import selbst bleibt gründlich und prüft die tatsächlichen Medien und Metadaten.

Der Audioplayer startet aus den bereits bekannten Namen, ohne für jede Aufnahme die Dateigröße abzufragen. Seine Startphase und die erste Clipprüfung haben Vorrang vor zusätzlichen Galerie-Scans und Rastervorschauen. Sobald die gewählte Aufnahme spielt und geprüft wurde, laufen diese Hintergrundaufträge weiter. Genauere Audiodaten und Breiten folgen anschließend; die Aufnahme läuft dabei an ihrer lokalen Position weiter.

Auch die fünf zugehörigen Fotos werden zuerst nur anhand ihrer Dateinamen gefunden. Deren Dateinamen-Zeitstempel sind im Kontextindex maßgeblich; widersprechende EXIF-Daten benannter Fotos werden dafür nicht zusätzlich eingelesen. Nur die ausgewählten Vorschaubilder werden dekodiert. Fotos ohne gültiges Namensdatum werden separat über Metadaten ergänzt und bremsen keine spätere Clipauswahl. Ohne passende Dateinamen ist eine erste Metadatensuche weiterhin nötig. Als Grundlage dienen die beim Playerstart bereits geladenen Fotos der Sammlung; für später hinzugekommene Fotos den Player erneut öffnen.


## Tags
Im Raster eine oder mehrere Dateien auswählen und über das Kontextmenü Tags zuweisen. Im Tagdialog einen Namen eingeben und „Tag zuweisen“ wählen; ohne Dateiauswahl kann kein leerer Tag angelegt werden. Tags lassen sich umbenennen oder von den Dateien entfernen. Nach der letzten Zuordnung verschwindet ein Tag automatisch.
Links stehen die im Zeitraum verfügbaren Tags alphabetisch. Mehrere gewählte Tags bilden einen UND-Filter; Reset entfernt den Filter. Es gibt keine Alben oder Albumkennzeichnungen.
Tags bleiben in den Einzel-Medien-YAMLs erhalten. yaml/library.sqlite dient als schneller Index und kann vollständig neu aufgebaut werden. Originalmedien werden durch Tagaktionen nicht verändert.

## Native Menüleiste
PhotoSuite verwendet ausschließlich native muda-Menüs: **PhotoSuite**, **File**, **Edit**, **View**, **Window**, **Help**. Auf macOS stehen sie am oberen Bildschirmrand. Ein zusätzlicher Kopfbereich entfällt. Edit → Find… (⌘F) öffnet den Suchdialog; View → Thumbnail Size wählt die Vorschaugröße.

- **File:** Open Library… (⌘O), Refresh Library (⌘R), Import… (⇧⌘I), Close Window.
- **PhotoSuite:** About PhotoSuite, Settings… (⌘,), Services, Hide und Quit PhotoSuite (⌘Q).
- **Edit:** Undo/Redo und Cut/Copy/Paste/Select All für fokussierte Texteingaben; Rotate Left/Right, Reset to EXIF Orientation und Play Video für die geöffnete Großansicht; Tags…, Keyboard Shortcuts… und Find… (⌘F).
- **View:** Show Library Sidebar, Square Thumbnails, Videos Only und Thumbnail Size mit fünf Stufen. Häkchen folgen dem aktuellen Zustand.
- **Window:** Minimize, Zoom, Enter Full Screen, Bring All to Front.
- **Help:** PhotoSuite Help mit integrierter Kurzanleitung.

Die Bildbefehle sind während Texteingabe, Dialogen und EXIF-Schreibaufträgen deaktiviert. Native Menü-Kürzel und Buttons führen dieselben Bildbefehle aus. Anwendungs- und Textkürzel sind dafür reserviert; Konflikte werden gemeldet. Bereits gespeicherte konfliktbehaftete Kürzel werden nicht still geändert; bei Ladefehler bleiben die gültigen Standardbindungen aktiv.

### Suche ohne dauerhafte Suchzeile
**Edit → Find… (⌘F)** öffnet ein separates Suchfenster. Eingaben filtern die Fotowand direkt. Schließen oder Escape erhält den Filter; „Filter zurücksetzen“ entfernt ihn. Ein aktiver Such-/Videofilter bleibt in der einzeiligen Fußzeile sichtbar. Der Bibliothekspfad steht nur im Fenstertitel, EXIF-Schreiben unter **PhotoSuite → Settings…**, die Vorschaugröße unter **View → Thumbnail Size**.

### Getrennte Ordner, drei Audioansichten
Alle neuen Audioimporte werden als Tagebuch unter `Jahr/audio/diary/aud_….ext` gespeichert. Kommentare liegen unter `Jahr/audio/comments/com_….m4a`; direkte Aufnahme am Foto ist über dessen Kontextmenü oder die Großansicht verfügbar. Die Kategorien unter Audio sind gemeinsame bzw. getrennte Wiedergabefilter für die Ordner diary und comments. Audio mischt beide Arten chronologisch; Tagebuch und Kommentare spielen nur ihren Bereich. Der Suchfilter begrenzt die sichtbaren Kacheln, nicht die Hörleiste des gewählten Bereichs. Unbekannte Namen erscheinen nur in der gemeinsamen Audioansicht.

Audio-Kategorien verwenden ausschließlich Jahr/audio/diary und Jahr/audio/comments. Der Kategorieordner bestimmt die Art; frühere Ablagen und Präfixregeln werden nicht unterstützt. Zugeordnete Kommentare verwenden für die Wiedergabe die Foto-Bezugszeit, unzugeordnete Aufnahmen ihre eigene Zeit. Es werden keine bestehenden Medien umbenannt oder verschoben.

### Jahr aufklappen
Ein aufgeklapptes Jahr zeigt direkt alle Monate. Der Jahresklick wählt die Jahresfotowand. Die obere Hörleiste öffnet die Jahreswiedergabe; im Playerfenster kann zwischen Tagebuch, Kommentare und Beide gewählt werden. Kontextfotos aus der Audiowiedergabe öffnen bei Bedarf das betreffende Jahr und markieren das Bild in der Fotowand. Keine zusätzliche Photos-Ebene.

### Tagfilter, Aufnahmedaten und Audioüberschrift
Die linke Spalte beginnt mit „Alles“, danach folgen die Jahre. Unter ihnen zeigt Tags die im Zeitraum verfügbaren Tags alphabetisch untereinander; lange Namen werden bei Platzmangel mit Tooltip gekürzt. Anklicken wählt einen Tag, erneutes Anklicken entfernt den Filter. Verwalten und Konfigurieren über Edit → Tags…; bestehende Kontextaktionen an einzelnen Medien bleiben verfügbar.

Unter Fotos stehen Datum und Uhrzeit statt des Dateinamens. Für korrekt benannte Dateien sofort, für andere nach kurzer Hintergrundprüfung. Ohne gültige Metadaten wird kein Datum geraten. Name, Pfad, Datumsquelle und Fehler finden sich im Tooltip. Neben der Datums-/Monats-/Jahresüberschrift steht nur noch Play/Pause und die Audioachse. Den separaten Player öffnet Window → Audio Player; einen anderen aktuellen Audiobereich startet View → Play Audio for Current View.

In der einzeiligen Fußzeile stehen zuerst geladene Medien gesamt, Photos, Audios und Videos; rechts folgen Schreibmodus, Filter, aktuelle Meldung und Fehler. Große Zahlen können auf schmalen Fenstern abgekürzt sein; der Tooltip zeigt die genauen Werte. Während der Sammlungssuche können die Zahlen noch wachsen.

## Audiokommentare aufnehmen
Am Foto per Rechtsklick **Audiokommentar …**, in der Großansicht **Aufnahme …** wählen. Mikrofon auswählen oder Systemstandard verwenden. Erst **Aufnehmen** fragt bei Bedarf nach macOS-Mikrofonzugriff. Danach sind Pause/Fortsetzen und Beenden verfügbar. Die Kurve zeigt den laufenden Pegelverlauf; für gute Qualität bei dauerhaft vollem Ausschlag Abstand vergrößern. Maximal eine Stunde pro Aufnahme.

Nach Beenden **Anhören** oder den roten Kreis für eine Neuaufnahme wählen; Neuaufnahme ersetzt die bisherige ungespeicherte Aufnahme. **Speichern** veröffentlicht eine neue M4A/AAC-Datei und deren Fotozuordnung. Schließen mit ungespeicherter Aufnahme fragt nach. Beim Speichern bitte warten. Verweigerte Berechtigungen in Systemeinstellungen → Datenschutz & Sicherheit → Mikrofon korrigieren. Mikrofonänderungen gelten nur für die Sitzung; andere Anwendungen und Systemstandard werden nicht umgestellt.

Ein 2026 aufgenommener Kommentar zu einem Foto von 2008 bleibt physisch unter 2026/audio/comments/com_20261113_143000.m4a und erscheint zur Foto-Bezugszeit im Player für 2008. Seine Referenz steht im Foto-Datensatz unter yaml/2008 mit vollständigem Fotodateinamen unter Jahr/Monat; Details siehe unten.

Scheitert nur die YAML-Zuordnung, ist die Audiodatei bereits sicher gespeichert. **Speichern** erneut versuchen: vorhandene Zuordnungen werden neu geladen und die eigene ergänzt, ohne eine zweite Audiokopie anzulegen. Abbrechen entfernt diese veröffentlichte Datei nicht. Nach einem Absturz kann der noch ungespeicherte Verweis verloren sein; keine automatische Löschung oder Rekonstruktion. Originalfotos und importierte Quellen bleiben unverändert.

Die Aufnahme wird über den roten Kreis gestartet oder nach Pause fortgesetzt; während sie läuft, zeigt derselbe Button zwei Pausebalken. Das Quadrat daneben beendet die Aufnahme, auch aus der Pause. Diese Steuerung bleibt beim Scrollen sichtbar. Die Mikrofonauswahl aktualisiert ihre Geräte beim Aufklappen. Gelbe und rote Hilfslinien markieren −18 und −6 dBFS: dazwischen liegt der Orientierungsbereich. Über Rot bleiben 6 dB bis zur digitalen Grenze bei 0 dBFS; bei häufigen Spitzen darüber leiser sprechen/mehr Abstand wählen bzw. die Eingangsverstärkung im System anpassen. Kein automatischer Eingriff in die Lautstärke.

Schließen erfolgt über das X rechts oben; der Schutz ungespeicherter Aufnahmen bleibt erhalten. Der aktuelle Aufnahmezustand steht zwischen den Aufnahmebuttons links und der Mikrofonauswahl rechts. Bei wenig Platz zeigt der Tooltip die vollständige Statusmeldung. Pegelhinweise stehen im Tooltip statt als zusätzliche Textzeile.

Häkchen unten rechts speichert und schließt die Aufnahme; X bricht ab und fragt bei ungesicherter Aufnahme nach. Beide Symbolbuttons sind so hoch wie die Fotovorschau. Der dichtere Verlauf zeigt alle 30 Pegelmessungen je Sekunde: grün unter der gelben Marke, gelb bis zur roten Marke, darüber rot. Die bisherige langsame Zeitachse bleibt erhalten.

Zum Korrigieren einer ungespeicherten Aufnahme pausieren und kurz auf den Abschnittsabschluss warten. In der Kurve klicken/ziehen, um die helle Markierung zu setzen. Play links neben dem roten Kreis spielt ab der Markierung, ein weiterer Klick pausiert das Vorhören. Der rote Kreis nimmt ab der Markierung auf: Der Anfang bleibt, der alte Rest wird durch den neuen Abschnitt ersetzt. Am Aufnahmeende wird einfach angehängt. Stop beendet die gesamte Aufnahme. Erst das Häkchen veröffentlicht die Datei; bestehende Kommentare werden nicht bearbeitet. Bei Einfügefehler bleibt der bisherige Arbeitsstand erhalten; erneut aufnehmen oder mit Stop den alten Stand bestätigen. Beim Zusammenfügen wird AAC gegebenenfalls neu kodiert.

Beim Pausieren bleibt die Kurve genau im bisherigen Ausschnitt und Maßstab stehen. Der Cursor kann im sichtbaren 32-Sekunden-Bereich gesetzt werden; die Aufnahme wird nicht nachträglich über die ganze Breite gestreckt.

## Foto-Kommentar-YAMLs und Index neu aufbauen
Audio-Dateien bleiben unter Aufnahmejahr/audio/comments/com_JJJJMMTT_HHMMSS[_NNN].m4a. Zum Foto 2008/09/img_20080916_035811.jpg gehört genau ein Datensatz unter yaml/2008/09/img_20080916_035811.jpg.yaml:

```yaml
version: 3
file: 2008/09/img_20080916_035811.jpg
comments:
  12345678-1234-1234-1234-123456789abc: 2026/audio/comments/com_20261113_143000.m4a
  22345678-1234-1234-1234-123456789abc: 2027/audio/comments/com_20270102_100000.m4a
```
Die Schlüssel sind GUIDs; alle Pfade beziehen sich auf die Bibliothekswurzel. Datum und Uhrzeit werden aus dem Audiobasename gelesen und nicht nochmals gespeichert. Kommentare werden im Aufnahmejahr und -monat angezeigt, unabhängig vom Fotojahr. Die Großansicht kann alle verknüpften Kommentare aus mehreren Jahren abspielen. Ein neuer Rücksprung vom Kommentar zum Foto gehört nicht zu dieser Änderung.

Kommentarverweise stehen im jeweiligen Foto-YAML; die SQLite-Tabelle audio_comments beschleunigt den Start. Speichern aktualisiert zuerst den Foto-Datensatz. Ein vollständiger Datenbank-Neuaufbau unter Settings liest die aktuellen Einzel-YAMLs; ältere Gesamtdateien bleiben unbeachtet.

Bei fehlerhaften neuen Quellen oder Abbruch bleibt der Index unverändert. Nach Veröffentlichung des Foto-YAMLs ist die Zuordnung ohne Gesamtindex rekonstruierbar. Wird ein Foto-Datensatz entfernt, stellt der Neuaufbau ihn nicht aus dem Cache wieder her. Audiodateien werden dadurch nicht gelöscht oder verschoben.

Die Jahresnavigation enthält ausschließlich Monate. Die obere Hörleiste umfasst das gewählte Jahr beziehungsweise ausschließlich den gewählten Monat. Das Fenster-Symbol zeigt den Jahresplayer; dort wählt der Dreifachschalter Tagebuch, Kommentare oder Beide. Ein vorhandenes Fenster folgt dem gewählten Zeitraum und behält den Kategorienfilter; Play in der oberen Leiste stellt Beide wieder her. Kategorien ohne Aufnahmen deaktivieren den Transport. Auf Alles-/Tagseiten umfasst die Hörleiste alle Audiojahre der Bibliothek.

Im Bereichsplayer stehen die Symbolbuttons zentriert: zurück/vorwärts springen jeweils 15 Sekunden, Play wird während Wiedergabe zu Pause. Der rote Kreis neben Play öffnet einen Audiokommentar zum mittleren hervorgehobenen Bild. Während Fotosuche oder noch nicht abgeschlossenem Seek ist er deaktiviert. Das Playerfenster wird dabei ausgeblendet und die Wiedergabe pausiert; anschließend im Aufnahmedialog selbst aufnehmen. Eine bestehende ungespeicherte Aufnahme wird nicht ersetzt.

Tags werden immer kleingeschrieben. Ältere Varianten wie Comment/COMMENT/comment werden beim Laden mit allen Dateizuordnungen vereinigt. Dateipfade werden dabei nicht verändert. Neue Speicherstände enthalten die normalisierten Tagnamen.

Fotos mit gespeicherten Audiokommentaren erhalten automatisch den Tag commented. Kommentaraufnahmen erhalten comment, normale Tagebuchaufnahmen diary. Speichern, Import, Laden, Index-Neuaufbau unter Settings sowie File → Refresh gleichen diese Tags mit den Zuordnungen und bekannten Medien ab. Andere Tags bleiben erhalten. File → Refresh scannt dafür die Foto-YAMLs im Hintergrund; die Galerie bleibt bedienbar. Bei ungültigen Daten wird kein leerer Ersatzkatalog gespeichert. Fehlende Medienreferenzen werden zur Sicherheit erhalten; das Entfernen von Audiodateien allein löscht keine Kommentarzuordnung.

### Kommentare direkt in der Großansicht hören
Datum und Uhrzeit stehen im Fenstertitel. Die beiden festen Aktionszeilen verwenden Symbolbuttons in derselben Größe wie der Recorder; die Bedeutung erscheint beim Darüberfahren. Links-/Rechtsdreiecke wechseln das Medium, Kreisbewegungspfeile drehen das Foto, der Punkt in der Rücksetzbewegung setzt die Sitzungsdrehung zurück. Tag-Symbol öffnet die Tagbearbeitung, der rote Kreis startet die Kommentaraufnahme direkt im Bildbetrachter.
Rechts neben den Navigationsbuttons spielt die Hörleiste ausschließlich Kommentare zum aktuellen Foto. Play wechselt bei Wiedergabe zu Pause; die Abschnittsbreiten werden nach der Dauerprüfung nachgeladen. Der Fensterbutton rechts öffnet den Jahresverlauf der aktuellen Aufnahme (ohne Kommentare: des Fotojahres) und ist auch ohne eigenen Bildkommentar verfügbar, wenn Jahresaudio existiert. Beim Bildwechsel wird fremde laufende Wiedergabe nicht als Kommentar des neuen Fotos angezeigt. Zähler und EXIF-Statustext stehen nicht mehr im Bildbereich; der Schreibmodus bleibt in Settings/Fußzeile und den Dreh-Tooltips erkennbar.

Die Großansichtssteuerung ist in drei gleich hohe Gruppen aufgeteilt: links Navigation/Bildaktionen, mittig Tags über dem Finder-Button, rechts Audio. „Im Finder anzeigen“ markiert das aktuelle Foto/Video in seinem Ordner und öffnet es nicht in einem anderen Programm. Alle Gruppen verwenden dieselben Theme-Flächen, Rahmen und Symbolgrößen.

### Audioleiste bereits beim Öffnen vorbereiten
Ein Jahr, einen Monat, eine Audiokategorie oder ein Foto mit Kommentaren öffnen: Die passende Hörleiste beginnt sofort, die Audiodauern im Hintergrund zu lesen. Die anfangs grauen Abschnitte erhalten nach und nach gemessene Breiten, ohne dass Play gedrückt werden muss. Es wird nichts automatisch abgespielt. Play nutzt die bereits bekannten Dauern; ein expliziter Start hat Vorrang vor der weiteren Vorbereitung. Bei schnellen Seitenwechseln wird nur die neueste Auswahl weiter vorbereitet. File → Refresh verwirft den Speicher-Cache, etwa nach extern geänderten Dateien.

`commented`, `comment` und `diary` sind automatisch verwaltete Tags für den schnellen Zugriff. Ein entfernter Fotoverweis entfernt commented bei der Aktualisierung; die weiterhin vorhandene Audiodatei bleibt comment. Nicht eingelesene Jahre werden bei einem laufenden Scan nicht vorschnell aus den Audiotags entfernt. Weitere manuell angelegte Tags bleiben erhalten.

### Jahresplayer und Kategorien
Die obere Hörleiste ist der Audiozugang für alle Übersichten. Im Playerfenster filtern Tagebuch / Kommentare / Beide die sichtbare Zeitachse und Wiedergabe. Bleibt die aktuelle Aufnahme enthalten, werden Position und Wiedergabe erhalten. Filter verändern keine Dateien. Die vollständige Quellliste wird unabhängig weiter geprüft; die Kategoriezuordnung kommt aus der Domäne über den Plattformadapter. Die bildbezogene Kommentarleiste der Großansicht bleibt auf das Foto beschränkt.

### Bezugsdatum und Zeitraum des Players
Tagebuchaufnahmen verwenden ihr eigenes Datum. Kommentare verwenden Datum und Uhrzeit des verknüpften Fotos: Ein 2026 aufgenommener Kommentar zu einem Foto von September 1980 erscheint in 1980 beziehungsweise 1980/09. Audio und YAML werden dabei nicht verschoben oder verändert. Das tatsächliche Aufnahmedatum bleibt in der Dateiliste separat sichtbar.

Der geöffnete Player folgt der Navigation in der Fotowand. Sein Kopf zeigt Jahr oder Jahr/Monat; darüber hinaus zeigt er über der Zeitachse die laufende Bezugszeit. Kategorienfilter und Pausenzustand bleiben beim Zeitraumwechsel erhalten. Unter den Transportbuttons folgen Trennlinie und chronologische Tabelle: Dateiname, Bezugsdatum, Aufnahmedatum. Sie verwendet dieselbe gefilterte Reihenfolge wie Zeitachse und Wiedergabe; Doppelklick springt zum Dateianfang. Leere Bereiche bleiben klar erkennbar und deaktiviert.

### Bibliotheksweite Audiowiedergabe unter Alles
„Alles“ verwendet einen expliziten bibliotheksweiten Bereich (`AudioViewScope` ohne Jahresgrenze, `DiaryTimeline::for_library`). Keine Auswahl eines Ersatzjahres. Tagebuchaufnahmen werden nach ihrem eigenen Datum, zugeordnete Kommentare nach Foto-Bezugsdatum einsortiert. Hörleiste, separates Fenster und Dateiliste teilen dieselbe Auswahl; Tagebuch/Kommentare/Beide bleiben als Kategorienfilter verfügbar. Der Playerkopf zeigt „Alles“. Jahres-/Monatsfilter bleiben davon getrennt. Während der Bibliotheksscan läuft, ergänzen neu geladene Aufnahmen den Bereich; noch nicht eingelesene Dateien werden nicht als bereits verfügbar ausgegeben. Bestehende Medien bleiben unverändert.

### Kontextfotos auch vor Play
Beim Öffnen und erneuten Einblenden des Players, Clipwechsel und Seek werden die fünf Kontextfotos zur bereiten Bezugsposition geladen, auch bei Pause und vor der ersten Wiedergabe. Die Audio-Bereitschaft und tatsächlicher Wiedergabestart sind getrennte Zustände: Bereitstehen gibt die Hintergrundpriorität für Fotos frei; gründliche Audio-Metadatenprüfung wartet weiterhin auf tatsächliche Wiedergabe. Keine sekündlichen Neuanfragen. Unbekannte Bezugszeiten und leere Filter entfernen alte Fotos und deaktivieren deren Aktionen. Zwischen Zeitraum-/Kategorienzeile und genauer Datumszeile liegen mindestens zwölf Punkte Abstand. Native Regressionen prüfen Öffnen ohne Play, Seek, verspätete Ergebnisse, unbekannte Zeiten, leere Auswahl und Geometrie.

### Zentrale YAML-Ablage
Bibliotheksverwaltung liegt unter `yaml/`: settings.yaml, runtime.yaml und library.sqlite. Einzelquellen bleiben unter yaml/Jahr/Monat/<vollständiger Dateiname>.yaml; Verweise bleiben relativ zur Bibliothekswurzel. Originalmedien behalten ihre Jahres-/Monats- beziehungsweise audio/diary- und audio/comments-Struktur.

Frühere Ablageorte außerhalb von yaml/ nicht einlesen, migrieren oder entfernen. Frühere Pfadspiegelungen innerhalb von yaml/ nicht umsortieren; ausschließlich die aktuelle flache Jahr-/Monatsablage unterstützen. Den zuletzt geöffneten Bibliothekspfad weiterhin lokal in macOS-Preferences halten. Leser erzeugen keine Verzeichnisse; Schreiboperationen legen nötige YAML-Unterordner nach Prüfung an. Gemeinsame Verzeichnisprüfung in metadata_fs; Symlinks und nicht reguläre Vorfahren ablehnen. Medienbaum und Medienscans lassen den reservierten yaml-Zweig aus. Der gemeinsame Metadatenscan liest Medien-YAMLs unter yaml/; der Kommentar-Neuaufbau verwendet daraus nur Foto-Kommentarzuordnungen, überspringt Konfigurationen/Index/Recovery-Dateien und traversiert keine Medienzweige. Beschädigte Quellen ersetzen keinen gültigen Index; Sicherungen eines beschädigten Index bleiben ebenfalls unter yaml/.

Die kanonischen Audioordner heißen `Jahr/audio/diary` und `Jahr/audio/comments`. Dateinamen bleiben `aud_JJJJMMTT_HHMMSS.ext` beziehungsweise `com_JJJJMMTT_HHMMSS[_NNN].m4a`. Import, Aufnahme, YAML-Verweise und Wiedergabe verwenden diese ausgeschriebenen Namen. Keine automatische Umbenennung bestehender Benutzerdateien oder Migration aus den ehemaligen Kurzordnern. YAML bleibt unverändert zentral unter yaml/.

## Import-Tags und Tagfilter im Raster
File → Import… übernimmt ausschließlich die geöffnete Bibliothek als Ziel. Ohne geöffnete Bibliothek sind Importmenü, Prüflauf und Importstart gesperrt; es gibt keine Zielauswahl. Im Dialog vorhandene Tags wählen oder neue anlegen (z. B. scan und dia). Alle Tagidentitäten werden zentral kleingeschrieben. Tags gelten für den gesamten Lauf; der Prüflauf zeigt sie und verändert keine Dateien. Import-Tags ausschließlich neu kopierten Dateien zuweisen; übersprungene Dateien einschließlich byteidentischer Ziele niemals umtaggen. Keine entsprechende Option anbieten. Bestehende Tags werden vereinigt, nicht ersetzt. Nach einem Dateikopierfehler keine Tagzuordnung. Ein nachträglicher Tagfehler erhält die verifizierte Kopie und wird separat im kompakten Protokoll gezeigt. Erfolgreiche Einzel-YAMLs bleiben auch bei Abbruch/Indexfehler erhalten.

Tags ausschließlich links unter den Jahren alphabetisch als vollbreite, gleich hohe Filterzeilen anzeigen; keine Tags/Reset-Zeile über dem Raster. Verfügbare Tags aus allen geladenen Medien des gewählten Zeitraums bestimmen, unabhängig von Textsuche und Tagfilter. Nicht verfügbare Tags ausblenden, ausgewählte Tags mit zentralem Theme deutlich markieren. Klick schaltet einzelne Tags um, mehrere Tags bilden eine UND-Schnittmenge. Keine Auswahl zeigt alle Medien einschließlich ungetaggter. Reset steht rechts neben der Überschrift Tags in derselben Zeile und hebt die Auswahl auf; ohne Auswahl bleibt er sichtbar und deaktiviert. Jahr/Monat/Alles bleibt beim Tagklick erhalten; Zeitraum-/Bibliothekswechsel setzt die Auswahl zurück. Während inkrementellen Ladens Auswahlen nicht wegen vorübergehend fehlender Mitgliedschaften verlieren. Projektion nach Katalogversion, Zeitraum und Medienbestand cachen; keinerlei Datei-/EXIF-Zugriff in der UI. Audio bleibt vom visuellen Tagfilter unabhängig.

## Medien-YAMLs als maßgebliche Tagquelle
`yaml/Jahr/Monat/<vollständiger Dateiname>.yaml` enthält Version 3 mit file, tags und comments. Vollständige Medienendung bleibt erhalten: `yaml/1980/09/img_19800916_035811.jpg.yaml`. Kommentare und Tags teilen denselben revisionsgesicherten Datensatz. Tag-Schreiber müssen comments erhalten, Kommentar-Schreiber tags erhalten. Foto, Video und Audio unterstützen; auch Medien ohne Kommentar erhalten beim Taggen eine Einzel-YAML. Keine alten zentralen Zuordnungen in Einzelquellen zurückschreiben; beim Neuaufbau stammen Mitgliedschaften ausschließlich aus aktuellen Medien-YAMLs. Keine Mediendateien oder EXIF-Tags verändern.

`yaml/library.sqlite` ist der vollständig rekonstruierbare Index für Tagzuordnungen, Kommentarverweise, Transkriptionsaufträge und Audiolängen. Maßgebliche Quellen sind ausschließlich die aktuellen Einzel-Medien-YAMLs und vorhandenen Medien. Einstellungen bleiben in yaml/settings.yaml beziehungsweise den appweiten Preferences; typisierter Betriebszustand in yaml/runtime.yaml. Keine Albumkennzeichnung, keine leeren Tagdefinitionen und keine separate Tagdefinitionsdatei. Alte große Gesamt-YAMLs werden weder gelesen, migriert, geschrieben noch gelöscht. Erst Einzel-YAML sicher speichern, danach SQLite transaktional aktualisieren. Settings → Datenbank → Datenbank aus Einzel-YAMLs neu aufbauen ersetzt den Index erst nach vollständig erfolgreichem Scan; Abbruch, Quellfehler oder konkurrierende Änderungen erhalten den bisherigen Index. Audiolängen sind ein Cache und werden nach Neuaufbau bei Bedarf neu gemessen.

Architektur: Fachliche Normalisierung und UND-Mitgliedschaft in TagCatalog/LibraryFile; Speichern, Import-Tagbatch und Neuaufbau in application/organization/index. Importorchestrierung und strukturierte Tagfehler in application/import. Repository-Ports liefern technische Einzeldatei-/Indexprimitive. Gemeinsamer Codec und gestreamter Dateiscanner ausschließlich in media_records_fs, injizierte Dateiadapter in tag_store/comments_fs. Scan pro Einzeldatei auf 16 MiB begrenzen; kein vollständiges Archiv roher YAML-Bytes im RAM. Höchstens ein Tagworker mit neuestem Folgeauftrag; Lade-/Neuaufbauaufträge bei Wechsel/Abbruch stoppen, bestätigte Speicherstände beim normalen Beenden weiterhin vollständig sichern. Audio-Priorität für Metadatenscans beachten, Wartende beim Beenden abbrechen. Fehlergrenzen: Einzel-Medien-YAML maximal 16 MiB; SQLite-Indizes ohne bisherige 32-MiB-Gesamtdateigrenze, keine systemweite Sperre zwischen App-Instanzen; unvermeidbare laufende OS-Aufrufe bleiben nicht sofort abbrechbar.

## Flache Medien-YAMLs unter Jahr/Monat
Alle dateibezogenen YAMLs liegen unter `yaml/Jahr/Monat/<vollständiger Dateiname>.yaml`, unabhängig von Foto, Video, Diary oder Kommentar. Keine audio-, diary-, comments- oder sonstigen Medien-Unterordner innerhalb der Medien-YAML-Ablage. Beispiele: `yaml/2026/11/aud_20261114_120000.wav.yaml` und `yaml/2026/11/com_20261114_130000.m4a.yaml`. Jahr/Monat aus gültigem Medien-Dateinamen bestimmen; bei fehlendem Namensdatum bekannte Jahres-/Monatsordner verwenden. Nicht bestimmbare Werte ausdrücklich als unbekannt ablegen, kein Datum erfinden. Kommentare verwenden dafür ihren tatsächlichen Aufnahmestart; das Foto-Bezugsdatum betrifft weiterhin nur die Wiedergabesortierung.

Das Feld file und die Kommentarverweise bleiben vollständige bibliotheksrelative Medienpfade. Echte Medien bleiben unverändert unter Jahr/Monat beziehungsweise Jahr/audio/diary und Jahr/audio/comments. Globale Einstellungen, Definitionen und Indizes bleiben direkt unter yaml/.

Keine automatische YAML-Umsortierung, Schemaerweiterung oder layout.yaml-Markierung. Nur das aktuelle Format und die aktuelle Ablage unterstützen. Falsch abgelegte Quellen beim Neuaufbau als Fehler melden und unverändert erhalten; keine echten Medien verschieben oder löschen.

## Mehrfachauswahl und Papierkorb im Fotoraster
Die Sidebar zeigt große Überschriften Jahre und Tags. Tags stehen alphabetisch in einzelnen vollbreiten Zeilen; sie filtern den gewählten Zeitraum mit UND-Verknüpfung. Die Tagleiste über dem Raster entfällt. Reset links hebt den Filter auf.

Ein Klick markiert eine Datei. Cmd-Klick (auch Ctrl-Klick) ergänzt oder entfernt einzelne Dateien, Shift-Klick wählt einen zusammenhängenden Bereich in der aktuellen Ansicht. Edit → Select All / Cmd+A wählt ohne Textfokus alle sichtbaren Dateien. Doppelklick öffnet ein Foto/Video. Ein Rechtsklick innerhalb einer Auswahl erhält alle markierten Dateien; auf einer anderen Datei startet er eine Einzelauswahl.

Tags bearbeiten gilt für alle ausgewählten Dateien. Das Häkchen ist gesetzt, wenn alle den Tag haben; eine teilweise Zuordnung wird beispielsweise als 2/3 angezeigt. Anklicken weist den Tag allen zu, Abwählen entfernt ihn von allen. Neue Tags lassen sich direkt der gesamten Auswahl zuweisen.

Bild/Video/Auswahl löschen ist rot dargestellt und öffnet zunächst eine Dateiliste zur Bestätigung. Erst In den Papierkorb startet das Verschieben. Es gibt keine endgültige Löschung. Fehler bleiben pro Datei sichtbar; Abbrechen verhindert weitere Dateischritte, bereits verschobene Dateien bleiben im Papierkorb. Tags, einzelne YAMLs und Kommentaraufnahmen werden nicht mit entfernt. Nach Abschluss wird die aktuelle Bibliothek unter Beibehaltung des Jahres-/Monatsbereichs aktualisiert. Laufende Speicherstände oder ungespeicherte Aufnahmen dürfen dabei nicht verworfen werden.


## Fotos in einen Scan-Ordner importieren
Im Importdialog unter Fotoablage zwischen Jahr/Monat (Standard) und Jahr/scans wählen. Im zweiten Modus werden ausschließlich Fotos ohne weitere Unterordner direkt unter dem jeweiligen Jahr in scans gespeichert, beispielsweise 2026/scans/img_20261114_121314.jpg. Das Jahr stammt wie bisher aus den vorhandenen Datumsinformationen; der Dateiname bleibt unverändert nach dem Importmuster aufgebaut. Fehlen gültige Foto-Aufnahmedaten, wird das ältere gültige Dateierstellungs- oder Inhaltsänderungsdatum ausdrücklich als Fallback verwendet. Die App verändert keine Quelldaten oder EXIF-Datumsfelder.

Videos behalten Jahr/Monat und Audio Jahr/audio/diary. Prüflauf und tatsächlicher Import verwenden dieselbe gewählte Ablage mit derselben Kollisionsprüfung: identische Bilder überspringen, unterschiedliche Inhalte mit Nummernzusatz kopieren. Tags wie scan oder dia können über die bestehende Import-Tagauswahl vergeben werden. Nach dem Import erscheint Scans unter dem betreffenden Jahr; Monatsansichten bleiben getrennt. Die Hörleiste in Scans enthält den Audiobereich des Jahres. Einzeldatei-YAMLs liegen weiterhin unter yaml/Jahr/Monat, auch wenn das Bild im scans-Ordner liegt.


## Datums-Fallback und farbige Importergebnisse
Beim Import haben gültige eingebettete Aufnahmezeiten weiterhin Vorrang. Audio verwendet danach wie bisher einen vollständigen Datums-/Uhrzeit-Dateinamen. Fehlt ein brauchbares Datum, verwendet PhotoSuite das ältere gültige Datum aus Dateierstellung und letzter Inhaltsänderung. Die Vergleichsreihenfolge basiert auf absoluten Zeitstempeln; der Dateiname und seine Zielordner verwenden die lokale Kalenderzeit des Macs. Zugriffszeit und Unix-ctime werden nicht verwendet. Der Fallback gilt für Fotos in Jahr/Monat und Jahr/scans sowie Videos; bei Audio bleibt die Prüfung einer echten, reinen Audioaufnahme vorgeschaltet. Sind auch die Dateisystemdaten unbrauchbar, schlägt die Datei fehl.

Grün bedeutet regulärer Erfolg beziehungsweise byteidentisch übersprungen. Gelb kennzeichnet Datums-Fallbacks, Nummernzusätze wegen Kollisionen, nur anhand des Namens übersprungene Videos oder einen Abbruch. Rot zeigt fehlgeschlagene Datei- oder Tagoperationen. Noch nicht abgeschlossene Schritte bleiben neutral. Die vollständigen Arbeitsschritte übernehmen nach Abschluss die Ergebnisstufe ihrer Datei; der Gesamtstatus berücksichtigt Warnungen und Fehler. Die kompakte Zeile nennt die Fallbackquelle ausdrücklich, Details und kopiertes Protokoll bleiben lesbarer Text ohne Farbcodes.

Dateisystemdaten können durch Kopieren oder Wiederherstellen verändert worden sein. Ihre Verwendung legt die Importbenennung fest und beweist kein ursprüngliches Aufnahmedatum; Medienbytes und EXIF bleiben unverändert.


## Kompakter Importdialog
Quelle und Ziel stehen nebeneinander in eigenen dezent gerahmten Gruppen. Tags stehen als eigene Gruppe darunter. Unter Ziel stehen die geöffnete Bibliothek und die Ablagewahl Jahr/Monat oder Jahr/scans; die Zielbibliothek kann hier nicht geändert werden. Tags darunter werden als kompakte auswählbare Elemente gezeigt. Ein ausgewählter Tag erscheint nur einmal und kann erneut angeklickt werden, um ihn abzuwählen.

Import-Tags werden ausschließlich neu kopierten Dateien zugewiesen. Byteidentisch oder wegen eines vorhandenen Videonamens übersprungene Dateien bleiben einschließlich ihrer Tags unverändert; die frühere Option dafür entfällt. Die separate Duplikatsuche liegt unter File → Find Duplicates… und benötigt keine Importquelle. Beim Schließen wird eine laufende Prüfung abgebrochen; bereits abgeschlossene Papierkorbaktionen werden weiter quittiert.


## Bibliothek auf einem langsamen externen Datenträger öffnen
Beim automatischen Öffnen zeigt PhotoSuite einen Wartedialog mit Spinner, Bibliothekspfad, aktueller Zugriffsphase und Versuchsanzahl. Antwortet der Datenträger noch nicht, bleibt die Oberfläche bedienbar. Nach einem fehlgeschlagenen Zugriff wird nach fünf Sekunden erneut probiert; solange ein Zugriff noch läuft, wird kein weiterer gestartet.

Abbrechen oder das Titel-X beendet das Warten und startet ohne geöffnete Bibliothek. Andere Bibliothek öffnen lässt dich sofort einen anderen Ordner wählen. Der bisher gespeicherte Bibliothekspfad bleibt bei Abbruch und Zeitablauf erhalten. Nach maximal einer Minute zeigt die leere Ansicht Bibliothek aktuell nicht erreichbar. mit Erneut versuchen und Andere Bibliothek öffnen. Eine verspätete Antwort öffnet die alte Sammlung nicht ungefragt. Bei einem Retry kann ein noch laufender alter Betriebssystemzugriff zunächst weiter warten; es werden keine konkurrierenden Gerätezugriffe erzeugt.

Sobald die Bibliothek erreichbar ist, beginnt der normale schrittweise Medienscan. Große Sammlungen dürfen dafür länger als eine Minute brauchen. Ein ungültiges YAML wird weiterhin als Einstellungsfehler gemeldet und unverändert erhalten; die App behauptet nicht, dass der Datenträger sicher im Standby war.


## Schnelle Audioübersicht
Die Hörleisten verwenden gespeicherte Längen aus den Tabellen audio_durations/audio_verifications in `yaml/library.sqlite`, sobald diese im Hintergrund gelesen wurden. Maßgeblich bleiben die vorhandenen Audiodateien; ein Cacheeintrag erzeugt keine zusätzliche Aufnahme. Fehlende Längen werden zunächst geschätzt. Neue oder veränderte Aufnahmen werden im Hintergrund gemessen; stammt die letzte vollständige Prüfung von einem früheren lokalen Kalendertag, werden zusätzlich alle vorhandenen Aufnahmen des betroffenen Jahres neu geprüft und veraltete Einträge entfernt. Anschließend wird der Jahrescache gesammelt gespeichert. Es gibt kein vorheriges Leeren und keinen täglichen Wartedialog.

`last_full_verified` wird ausschließlich nach erfolgreicher Gesamtprüfung aktualisiert. Ein nicht erreichbarer Datenträger oder Abbruch leert den gespeicherten Cache nicht. Abspielbarkeit und Metadaten werden unabhängig von den Anzeigehinweisen geprüft; korrigierte Längen können die Spurbreiten verändern. Der Cache ist abgeleitet und darf bei Bedarf entfernt werden; er wird beim nächsten Audio-Bereichsladen neu aufgebaut. Seine Entfernung verändert keine Originale, Tags oder Foto-Kommentarzuordnungen. Ein Tageswechsel bei unverändert geöffneter Ansicht löst keinen zusätzlichen Timer aus; geprüft wird beim nächsten Bereichsladen.


### Aufnahme in der Großansicht
Die Audiogruppe hat zwei Zeilen: oben Play, Kommentarzeitleiste und Jahresplayer; darunter Aufnahme/Pause, Pegelverlauf in gleicher Höhe wie die Zeitleiste, Pegelanzeige und Mikrofonwahl. Der Mikrofonbutton unter dem Jahresplayer öffnet den vollständigen bisherigen Aufnahmedialog. Ein laufender oder pausierter Take bleibt beim Wechsel unverändert erhalten. Das Mikrofon wird erst durch ausdrückliches Starten einer Aufnahme geöffnet.

Der rote Kreis startet, zwei Balken pausieren; in Pause setzt der rote Kreis ab der Markierung fort und ersetzt den bisherigen Rest wie im vollständigen Dialog. Gelbe und rote Grenzlinien entsprechen dessen Sprachpegelbereich (−18 bis −6 dBFS), oberhalb Rot bleiben sechs dB Reserve. Im pausierten Verlauf lässt sich die Position wählen. Ein Häkchen erscheint bei einer ungespeicherten Aufnahme und beendet/speichert sie über den bisherigen sicheren Ablauf. Vorhören und weitere Details sind im vollständigen Dialog verfügbar. Die normale gespeicherte Kommentarwiedergabe ist während eines ungespeicherten Takes gesperrt.

Bei laufender Inline-Aufnahme schließt ein Bildwechsel den bisherigen Kommentar ab, speichert ihn und startet anschließend zum neuen Foto. Bei pausierter Aufnahme oder Schließen bleibt die Rückfrage Speichern/Verwerfen erhalten; nichts wird still entfernt. Fehler sind in der Fußzeile beziehungsweise im vollständigen Dialog sichtbar. Bei schmalen Fenstern rückt die Audiogruppe unter die übrigen Bediengruppen, ohne horizontalen Scroller.


### Mehrere Fotos nacheinander kommentieren
In der Großansicht die Aufnahme starten und zum nächsten oder vorherigen Foto wechseln — per Pfeiltaste, Navigationsbutton oder Doppelklick auf ein anderes Foto im Raster. Die aktuelle Aufnahme wird erst fertiggestellt, kopiert und dem bisherigen Foto zugeordnet. Danach wechselt die Großansicht zum neuen Foto und startet dort mit dem ausgewählten Mikrofon eine neue Aufnahme. Während dieser kurzen Speicherphase bitte warten; weitere Bildwechsel werden nicht vorgemerkt. Die Pfeilnavigation überspringt Videos in diesem Modus.

Bei einem Speicher-/Zuordnungsfehler bleibt das bisherige Foto samt Aufnahme erhalten, ohne automatischen Neustart. Über das Häkchen oder den Dialog lässt sich erneut speichern. Falls erst der Mikrofon-Neustart scheitert, ist der vorherige Kommentar bereits sicher gespeichert und am neuen Foto wird der Fehler angezeigt. Bei Pause gibt es keinen automatischen Wechsel; Schließen fragt weiterhin nach Speichern/Verwerfen und widerruft einen noch geplanten Neustart. Wird die Großansicht durch eine andere Bereichsauswahl geschlossen, erscheint die laufende Aufnahme im vollständigen Dialog. Beide Audiospuren und die Pegelanzeige sind in der Großansicht jetzt 34 Punkte hoch und damit bündig zu den Buttons.


## Lokale Transkription vorbereiten
PhotoSuite → Settings… → Transkription funktioniert auch ohne geöffnete Bibliothek. Wähle eine der 33 offiziell bereitgestellten GGML-Modellvarianten und die Aufnahmesprache, alternativ automatische Spracherkennung. Voreingestellt sind das unquantisierte large-v3-turbo und Deutsch entsprechend dem Vergleichsprojekt. .en-Varianten sind ausschließlich Englisch; Kantonesisch ist nur bei Large-v3 verfügbar. Die Liste nennt den Downloadumfang; der Arbeitsspeicherbedarf kommt zusätzlich hinzu. Q5/Q8 kennzeichnen platzsparend quantisierte Varianten.

„Auswahl bestätigen …“ zeigt Modell, Sprache und Größe vor dem eigentlichen Start. „Herunterladen und übernehmen“ lädt nur das ausgewählte Modell; vorhandene passende Dateien werden geprüft und wiederverwendet. Fortschritt unterscheidet Herunterladen, SHA-256-Prüfung und Speichern. Erst nach korrekter Größe und Prüfsumme wird die Auswahl dauerhaft übernommen. Das Schließen des Einstellungsfensters lässt einen begonnenen Download weiterlaufen; Abbrechen stoppt ihn und entfernt die eigene Teildatei. Ein späterer Versuch beginnt erneut, ohne Download-Resume. Ein bereits vollständig veröffentlichtes Modell darf nach spätem Abbruch oder einem Preferences-Konflikt erhalten bleiben; die Übernahme der Auswahl wird separat bestätigt oder als Fehler gemeldet.

Speicherorte werden im Reiter vollständig ausgewiesen; lange Pfade sind per Tooltip lesbar:
- Modelle: `~/Library/Application Support/PhotoSuite/Whisper/models/ggml-<Modell>.bin`
- Globale Auswahl: `~/Library/Preferences/de.photosuite.PhotoSuite.transcription.plist`

Beides bleibt außerhalb der Fotobibliotheken und wird von allen Sammlungen verwendet. „Im Finder anzeigen“ markiert das geprüfte aktive Modell. „Lokalen Modellstatus erneut prüfen“ liest die gespeicherte Auswahl erneut und prüft vorhandene Gewichte. Der Bibliotheks-Locator sowie yaml/settings.yaml werden um keine Transkriptionswerte erweitert. Audio-/Videodateien werden lokal verarbeitet und nicht hochgeladen; nur Modellgewichte werden vom offiziellen Modellbestand heruntergeladen. Für Download/Hash werden macOS-Systembibliotheken benutzt, kein separates curl, Python oder .NET zur Laufzeit.

Nach der Modellvorbereitung verarbeitet PhotoSuite automatisch Audio und Videos der geöffneten Bibliothek. whisper-rs bindet die Engine statisch ein, einschließlich Metal-Beschleunigung; keine separate Whisper-, .NET- oder FFmpeg-Installation zur Laufzeit. Nur der erste von macOS lesbare Audiotrack eines Videos wird transkribiert. Große Modelle benötigen zusätzlich zum Downloadumfang beträchtlichen Arbeitsspeicher.

Rechts der Hörleiste öffnet der Dokumentbutton die Transkriptionssteuerung. Ein Spinner zeigt Arbeit an, zwei Balken Pause oder Warten. Das Popup bleibt bei der Bedienung und bei Klicks außerhalb geöffnet; ein erneuter Klick auf den Fortschrittsbutton schließt es. Es wächst mit dem Inhalt; die kompakten Queue-Zeilen sind bei begrenzter Fensterhöhe scrollbar. Titel, Zähler, Status und Aktionen stehen in einer Zeile. Die Gesamtsteuerung bleibt darunter sichtbar. Übersicht, Fehler und Ergebnislog sind getrennt anwählbar; lange Details lassen sich mit Zurück/Weiter vollständig lesen. Es zeigt die gesamte Bibliothekswarteschlange unabhängig vom aktuellen Foto-/Tagfilter: Fortschritt, aktuelle Datei, Fehler, Pause/Fortsetzen per Symbolbutton, Fehler erneut versuchen und Bestandsprüfung. Bei fehlendem Modell oder laufender Aufnahme wartet die Verarbeitung. Ein begonnener Modelldownload wird nicht durch die Queue-Pause beendet; dafür gibt es den separaten Abbruch in Settings.

Abgeschlossene Ergebnisse bleiben beim Pausieren, Abbruch und Neustart erhalten. Eine unterbrochene Datei beginnt erneut von vorn. Die Warteschlange liegt in yaml/library.sqlite; Pause/Stopp in yaml/runtime.yaml. Während tatsächlicher Verarbeitung verhindert PhotoSuite automatischen System-Ruhezustand; danach wird die Sperre freigegeben. Der Bildschirm darf schlafen. Manueller Ruhezustand, Deckelschließen oder kritischer Akkustand werden dadurch nicht verhindert.

Transkripte liegen im gemeinsamen Medien-YAML unter yaml/Jahr/Monat/<Dateiname>.yaml: Fotokommentare beim zugeordneten Foto, Tagebuch und Video jeweils beim eigenen Medium. Ein optionales transcripts-Feld enthält pro relativem Audio-/Videopfad Status (complete/no_speech/no_audio), Modell, Sprache, Dateiversion, Text und zeitliche Segmente. YAML serialisiert Zeilenumbrüche und Sonderzeichen sicher. Tags und Kommentarverweise bleiben erhalten; Originalmedien werden nicht geändert. Bei Modellwechsel werden aktuelle vorhandene Texte nicht automatisch ersetzt. Aktualität wird anhand Größe und Änderungszeit geprüft; absichtlich unveränderte Werte trotz Inhaltsänderung lassen sich so nicht erkennen. Pro Medien-YAML gelten 16 MiB, pro Transkript maximal 2 MiB Text und 50000 Abschnitte.

Modellkatalog und Hashes stammen aus dem [offiziellen Modellrepository](https://huggingface.co/ggerganov/whisper.cpp/tree/5359861c739e955e79d9a303bcbc70fb988958b1). Der explizite HTTPS-Test `python3 scripts/check_model_download.py --network` lädt keine Gewichte. Ein echter Inference-Test kann mit einer vorhandenen geprüften tiny-q5_1-Datei über `WHISPER_TEST_MODEL=/pfad/ggml-tiny-q5_1.bin cargo test --bin photosuite native_whisper_transcribes_real_speech -- --ignored --nocapture` gestartet werden. Er benutzt das öffentliche Sample tests/fixtures/jfk.wav aus [whisper.cpp v1.9.5](https://github.com/ggml-org/whisper.cpp/blob/v1.9.5/samples/jfk.wav) sowie eine temporäre AAC-Konvertierung; keine privaten Aufnahmen oder Mikrofone.


Falls eine frühere Version beim Transkribieren „budget breached: Nodes“ meldete: Ein zu niedriges YAML-Strukturlimit wurde für große Warteschlangen/Transkripte korrigiert. Nach dem Update im Transkriptions-Popup „Dateien erneut prüfen“ und bei gespeicherten Dateifehlern „Fehler erneut versuchen“ wählen. YAMLs oder Originalmedien müssen dafür nicht gelöscht werden. Andere Budgetmeldungen enthalten einen konkreten Grenztyp und sollten mit vollständigem Meldungstext geprüft werden.

„Letzte Texte“ zeigt ein flüchtiges Live-Protokoll der letzten 16 erkannten Abschnitte: älteste oben, neueste unten. Beim Start einer Datei erscheint deren Name fett, auch bevor der erste Text erkannt ist. Neue Funde folgen automatisch auf der neuesten Seite; bei kleinen Fenstern sind ältere Seiten über Zurück/Weiter erreichbar. Lange Zeilen sind per Tooltip lesbar. Es sind vorläufige Vorschauen, maximal 2000 Zeichen je Abschnitt; vollständige bestätigte Texte bleiben im Medien-YAML. Das Protokoll wird beim Bibliothekswechsel geleert und nicht dauerhaft gespeichert.


## Geodaten vorbereiten
PhotoSuite → Settings… → Geodaten funktioniert auch ohne geöffnete Bibliothek. „Offline-Geodaten aktivieren und bereithalten“ anwählen und „Prüfen und vorbereiten“ drücken. ZIP und SQLite-Import werden getrennt geprüft; fehlende oder beschädigte Daten werden bei Bedarf neu vorbereitet. „SQLite aus ZIP neu aufbauen“ erzwingt einen erneuten Import aus dem geprüften lokalen ZIP. Fortschritt und Abbruch sind verfügbar. Gültige lokale Dateien werden wiederverwendet; Deaktivieren löscht weder ZIP noch Datenbank. Der Dialog zeigt die importierte Ortszahl und den Importzeitpunkt.
Das ZIP bleibt unter ~/Library/Application Support/PhotoSuite/GeoNames/cities500.zip; daneben liegt places.sqlite mit den importierten Ortsdaten und räumlichem Index. Die appweite Auswahl liegt unter ~/Library/Preferences/de.photosuite.PhotoSuite.geodata.plist. Alle drei Pfade sind im Dialog mit Tooltip sichtbar; „Im Finder anzeigen“ zeigt die geprüfte Datei. Quelle: https://download.geonames.org/export/dump/cities500.zip, GeoNames, CC BY 4.0. Die Bild-Ortssuche verwendet diese lokalen Daten; Originalmedien und Bibliotheks-YAMLs bleiben unverändert.


## Ort eines Fotos anzeigen
Bei sichtbaren Fotos werden GPS-Metadaten im Hintergrund geprüft. Ein kleiner gezeichneter Globus erscheint neben den Tag-Badges, wenn gültige Koordinaten bekannt sind. Ein Klick öffnet den Ortsdialog. Alternativ im Raster oder direkt am Bild in der Großansicht rechtsklicken und „Ort anzeigen …“ wählen.
Der Dialog zeigt den nächstgelegenen Ort, die Luftlinie zum Ortsmittelpunkt sowie Länder-/Regionscodes des gefundenen Ortes. Das ist eine Orientierung, keine Prüfung der tatsächlichen Ländergrenzen. Ohne Koordinaten erscheint ein Hinweis, bei unvollständigen/ungültigen GPS-Daten eine verständliche Fehlermeldung. Fehlen die Offline-Geodaten, führt der Dialog zu deren Einstellungen. Schließen beziehungsweise Escape bricht die Suche ab; Ergebnisse alter Bildanfragen werden ignoriert.
Der bildbezogene Cache liegt ausschließlich in der Tabelle media_geo in yaml/library.sqlite, mit Fremdschlüssel zum Medium und Herkunft des GeoNames-Datensatzes. Keine Geo-Felder oder zusätzliche Dateien in den Medien-YAMLs. Geänderte Bilder beziehungsweise Ortsdaten werden bei Bedarf neu berechnet. Nach vollständigem Datenbank-Neuaufbau werden die Werte erneut aus Originalbildern und GeoNames gewonnen.
Falls bereits eine ältere Bibliotheksdatenbank existiert, nach dem Update einmal Settings → Datenbank → Datenbank aus Einzel-YAMLs neu aufbauen wählen. Es erfolgt keine Migration des alten Indexschemas. Die maßgeblichen Einzel-YAMLs und Originalmedien bleiben erhalten.


## Bibliotheksweite GPS-Vorprüfung vor Transkription
Alle Fotos der vollständig eingelesenen Bibliothek werden unabhängig von Jahr-, Such- und Tagfiltern vor der Audio-/Video-Inferenz seriell auf EXIF-GPS geprüft. Die Anwendungssitzung `geo_sweep::Session` verwendet ausschließlich den injizierten `media_geo::Repository`-Port. Ein Worker, begrenzter Fortschrittskanal und höchstens 16 letzte Fehler; Generationen verhindern veraltete Ergebnisse beim Bibliothekswechsel. Audio-I/O hat Vorrang. Keine Dateizugriffe im UI-Thread.

Bestehende SQLite-Statuswerte bleiben erhalten: `available` entspricht COMPLETED, `missing` NODATA, `invalid` einem Prüfungsfehler. Ohne aktuellen Cacheeintrag ist ein Foto ausstehend (PENDING); dafür keine zweite Queue-Tabelle oder YAML-Liste führen. Größe und Änderungszeit bestimmen den Dateistand. Eine Wiederaufnahme überprüft Dateistände und nutzt unveränderte erfolgreiche/fehlende GPS-Ergebnisse weiter; fehlerhafte EXIF-Daten dürfen erneut geprüft werden. Reine Zugriffsfehler ohne lesbaren Dateistand erscheinen im Fortschrittsdialog. Nach Datenbankverlust werden die Ergebnisse ausschließlich aus Originalen neu berechnet. Keine GPS-Werte in Medien-YAMLs.

Das Transkriptionspopup zeigt GPS-Fortschritt, Anzahl mit/ohne Koordinaten und Fehler sowie den aktuellen Dateinamen. Ein gemeinsamer Pause/Fortsetzen-Button steuert alle Schritte; bei Programmstart automatisch beginnen. Kein zusätzlicher Abbrechen-Button. „Dateien erneut prüfen“ startet auch die GPS-Prüfung erneut. Fehlende/ungültige GPS-Daten einzelner Fotos verhindern die nachfolgende Transkription nicht; unvollständiges Bibliotheksinventar und unerwarteter Workerabbruch dagegen schon. Vorprüfung und Ortspopup verwenden gemeinsam photo_location::PreparedSearch für Datensatzprüfung, Cachegültigkeit, Suche und Veröffentlichung; die Vorprüfung benötigt keinen Download und kein Whisper-Modell. Aktuelles Indexschema bleibt Version 2.


## Ortsfilter im Bibliotheksbaum
Unter Tags folgt die Überschrift Orte im gleichen Theme-Stil. Ausgeschriebene Länder, vorhandene Regionen/Bundesländer und Orte bilden einen alphabetisch nach Anzeigenamen geordneten Baum. Länder und Regionen starten geschlossen. Länder verwenden dieselbe gerahmte tree_header-Komponente wie Jahre: Die gesamte Kopfzeile klappt auf/zu und schaltet den Landfilter. Bei Regionen bleiben Aufklapppfeil und Filternamenszeile getrennt. Namen nicht als Identitäten benutzen: Land über Code, Region über Land+admin1-Code, Ort über GeoNames-ID. Mehrere Ortsbedingungen bilden eine ODER-Vereinigung; Tagfilter bleiben eine UND-Schnittmenge und gelten zusätzlich zum Ortsfilter und Zeitraum. Keine Ortsauswahl zeigt auch Medien ohne GPS. Reset rechtsbündig neben Orte; Zeitraumwechsel setzt die Ortsauswahl zurück. Auf jeder Ebene die Anzahl unterschiedlicher Medienpfade im gewählten Zeitraum rechtsbündig anzeigen, unabhängig von aktiven Tag-/Ortsfiltern. Nicht verfügbare Knoten ausblenden, keine künstliche Region für leere/00-Codes erfinden. Länder-/Regionszuordnung stammt vom nächstgelegenen GeoNames-Ort, nicht aus einer geografischen Grenzprüfung.


application/place_filter hält RAM-Projektion und Filterregeln; media_geo::LocationIndex liest ausschließlich abgeleitete SQLite-Zuordnungen im Hintergrund. Ein serieller Worker, kooperativer Abbruch, Wurzel-/Abbruchprüfung vor Übernahme und begrenzter Antwortkanal. Aktualisierungen aus GPS-Prüfung, Ortspopup und Inventaränderung bündeln; keine periodischen Vollabfragen bei Ruhe, kein Dateizugriff im Renderer. Verfügbare Optionen pro Indexrevision/Medienzahl/Zeitraum zwischenspeichern. Raster, Großansicht und Mehrfachauswahl nutzen dieselbe gefilterte Medienliste; bei Filterschritten Auswahl zurücksetzen. Audio-Fotofokus hebt Ortsfilter auf.

Die GPS-Vorprüfung ergänzt bei vorbereiteten/aktivierten Offline-Geodaten auch die nächste Ortszuordnung. GeoNames einmal pro Durchlauf prüfen, aktuelle Zuordnungen anhand des Datensatzhashs wiederverwenden. Neue Geodatenvorbereitung löst eine erneute Prüfung aus. Kein automatischer Download, keine Ortsdaten in Medien-YAMLs und kein neues Indexschema. Tests sichern Sortierung, Gruppierung/Deduplizierung, Zeitraum, ODER zwischen Orten und zusätzlich AND mit Tags, unbekannte GPS-Daten ohne Filter, SQLite-Leseport und tatsächliche Klicks auf Land/Ort/Reset ab.


## Kompakte Verarbeitungs- und Ortsanzeige
Das angeheftete Fortschrittspopup trägt die Überschrift Verarbeitung und trennt Übersicht, Fehler und Live-Text. Übersicht zeigt dauerhaft alle acht Schritte (Audiobestand, Audiodauern, Medienzuordnungen, Audio-Jahresübersicht, GPS/Orte, Whisper-Modell, Transkriptionsprüfung, Transkription) als große, einzeln gerahmte vertikale Kacheln mit Fortschrittsbalken, Zusatzinformationen und eigenem Wiederholen-Symbolbutton. Statuschip und verständlicher Phasentext stehen darüber. Pause/Fortsetzen und erneute Prüfung bleiben auf allen Reitern als 34-Punkte-Transport-Symbolbuttons erreichbar; Fehler erneut versuchen hat dieselbe Höhe und bleibt ein Textbutton; ohne Bibliothek sind Bibliotheksaktionen deaktiviert. Modell-/Spracheinstellungen liegen in Whisper-Modell, Geodateneinstellungen in GPS & Orte; letzte Ergebnisdatei, Finder-Aktion und Ruhezustandshinweis liegen in Transkription. Kein separater Details-Reiter. Interne Aktionen, Außenklick und Escape schließen dieses Popup weiterhin nicht.

Ortsdialog: Dateikontext, nächster Ort mit Länder-/Regionscode und Luftlinie, getrennte GPS-Fläche mit Kopieraktion. Fehlende GPS-Daten und nicht vorbereitete Offline-Daten als erklärende Hinweise, tatsächliche Fehler kontrastreich und vollständig seitenweise darstellen. Herkunft/Orientierungscharakter des GeoNames-Ergebnisses sichtbar lassen. X/Escape und bestehende Abbruchlogik erhalten.

Beide Ansichten verwenden zentrale Theme-Farben, compact_group/status_label und die gemeinsamen reinen Präsentationshelfer in presentation/processing_ui. Normale Textgröße, kompakte Abstände, lange Dateinamen/Ortsnamen einzeilig mit vollständigem Tooltip. Die Queue-Übersicht darf für die großen Kacheln bei begrenzter Fensterhöhe vertikal scrollen; Gesamtsteuerung außerhalb der Liste festhalten. Ortsdialog und übrige Popup-Reiter benötigen keine Scrollbereiche; lange Fehler und Live-Texte sind paginiert. Mindestfenster 360 × 400 auch bei langen Unicode-Inhalten prüfen. Fachliche Sitzungen, Persistenz und Worker bleiben unabhängig von der Darstellung. UI-Tests prüfen alle Ortszustände, Koordinatenkopie, Reiter/Betriebszustände, Begrenzungen und das angeheftete Öffnungsverhalten. Keine manuelle Sichtprüfung oder neuen Screenshots behaupten; Screenshot-Aktualisierung bleibt auf Benutzerwunsch auf später verschoben.

Im Ortsbaum bietet das Kontextmenü eines Landes zusätzlich „Alle Orte aufklappen“ und „Alle Orte einklappen“. Die Aktion betrifft alle aktuell verfügbaren Länder und Regionen und verändert keine Filterauswahl. Öffnungszustände verwenden bibliotheksgebundene Länder-/Regions-IDs; neue Knoten sind standardmäßig geschlossen.


Bibliotheksindizes lassen sich unter **Settings → Datenbank** verwalten. Das Aktivitätspopup zeigt auch Fehler beim Prüfen des Whisper-Modells und beim Laden/Speichern der Warteschlange. **Erneut starten** beziehungsweise **Fehler erneut versuchen** nimmt unterbrochene Verarbeitung wieder auf; erfolgreich geprüfte GPS-Daten müssen dafür nicht erneut eingelesen werden. Eine fehlende Modellinstallation lässt sich weiterhin über **Modell einrichten …** vorbereiten. Bei unvollständigem Medienbestand stößt **Dateien erneut prüfen** ein neues Einlesen der Bibliothek an. Ein Retry während laufender Verarbeitung wird nach dem aktuellen Auftrag übernommen.


Ein Fehler „Medien-YAML gehört zu einer anderen Datei“ nennt die YAML, den erwarteten Medienpfad und den darin enthaltenen Pfad. Das kann bei gleichen Namen in verschiedenen Medienordnern oder nach manuellen Verschiebungen vorkommen. Der Auftrag bleibt als Konflikt sichtbar; andere Medien werden weiter transkribiert. Bestehende Tags, Kommentare und Transkripte der bereits zugeordneten Datei bleiben erhalten. Ein erneuter Versuch allein löst eine widersprüchliche Dateizuordnung nicht auf.


### Schneller Audiostart und Hintergrundverarbeitung
Die Hörleiste zeigt beim Öffnen zunächst den gespeicherten SQLite-Stand. Dafür werden keine Audiodateien gelesen; neue oder entfernte Aufnahmen werden später sichtbar. Unter Alles erhält jedes Bezugsjahr einen Block, dessen Breite seiner gesamten Audiodauer entspricht. Kommentare zählen zum Datum des Fotos.

Das Aktivitätspopup zeigt nacheinander Audiobestand, Dauern, gegebenenfalls fehlende Medienzuordnungen, Jahresübersicht, GPS/Orte und zuletzt Transkription. Der letzte Schritt beginnt erst nach zwei Sekunden stabiler Bereitschaft. Die Queue startet bei jedem Programmstart automatisch. Ein gemeinsamer Pause/Fortsetzen-Symbolbutton betrifft alle Wartungsschritte; Vorschaubilder und ausdrücklich gestartete Wiedergabe bleiben nutzbar. Bereits vorhandene Dauern werden wiederverwendet; die Tageswartung aktualisiert pro UTC-Tag einen Bereich in fester Reihenfolge. Medienzuordnungen zeigen geprüfte und gesamte Medien. Beim Fortsetzen verwendet die App bereits bestätigte SQLite-Batches. Nach Verlust der Datenbank werden Zuordnungen aus Einzel-YAMLs, Dauern aus Originalaufnahmen und Jahreswerte daraus neu aufgebaut.


### Einzelne Verarbeitungsschritte wiederholen
Jeder der acht Schritte hat wieder eine große eigene Kachel mit Beschreibung, Fortschrittsbalken und Zusatzinformationen. Der Reload-Symbolbutton rechts merkt genau diesen Schritt zur Wiederholung vor. Laufende Wartungsarbeit wird zunächst angehalten; notwendige abhängige Schritte folgen in der gemeinsamen Warteschlange. Bei pausierter Verarbeitung wartet auch die Wiederholung auf Fortsetzen. Eine erneute Dauerprüfung vermisst Audiodauern neu; die Zuordnungsprüfung baut Tags und Kommentarverweise aus den Medien-YAMLs neu auf. Bereits gültige Transkripte bleiben erhalten. Auf kleinen Fenstern scrollt nur die Kachelliste, die Gesamtsteuerung bleibt sichtbar.


Queue-Kacheln zeigen den Titel linksbündig und den Fortschrittszähler direkt rechts daneben, auch eingeklappt. Erfolgreich erledigte Schritte klappen automatisch zusammen und zeigen rechts Fertig; per Klick lassen sie sich wieder öffnen. Der aktuelle Arbeitsschritt bleibt geöffnet. Der Wiederholen-Button liegt rechts unten im geöffneten Inhalt. Modell-/Ortsinformationen stehen klein direkt unter dem Fortschrittsbalken; lange Angaben sind im Tooltip vollständig lesbar.


Beim normalen Beenden wird laufende Transkription abgebrochen und auf die tatsächliche Ressourcenfreigabe gewartet. Ein bereits begonnenes sicheres Speichern darf fertig werden; offene Aufträge bleiben für den nächsten Start erhalten. Das Beenden kann während eines nativen Aufrufs kurz dauern.

Der Reiter Details entfällt. Im aufgeklappten Schritt Whisper-Modell stehen Modell/Sprache und der Einstellungszugang; GPS & Orte enthält den Geodatenzugang. Das letzte Transkriptionsergebnis mit Finder-Button und Hinweise zum Ruhezustand stehen unter Transkription.
