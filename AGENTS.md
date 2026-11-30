# PhotoSuite – Arbeitsregeln für neue und laufende Chats

## Sofort orientieren
- Rust-Desktop-App für Fotos, Videos, Audio-Diaries und Fotokommentare. UI: egui/eframe, native macOS-Menüs/Player. Deutsche, verständliche Oberfläche.
- Diese Datei zuerst lesen. Danach nur die unten zur Aufgabe passenden Anleitungen und betroffenen Quellmodule lesen. Nicht standardmäßig die gesamte Architektur-/Reviewdokumentation oder den Chatverlauf aufarbeiten.
- Repository und Arbeitsbaum prüfen (`pwd`, `git status --short`). Vorhandene Änderungen erhalten; nichts ohne Auftrag zurücksetzen, committen oder installieren. Bei abweichenden Arbeitsverzeichnissen das tatsächliche Repository verifizieren.
- Aktuellen Code und gezielte Tests als Implementierungsstand prüfen. Anleitungen beschreiben Anforderungen, keine pauschale Garantie ihrer vollständigen Umsetzung.

## Fokussiert arbeiten
- Den konkreten Auftrag vollständig lösen. Keine zusätzlichen Features, umfassenden Refactorings, Abhängigkeitsupdates oder projektweiten Aufräumaktionen ohne sachlichen Bezug.
- Vor dem Editieren den betroffenen Ablauf und seine Schichtengrenzen kurz bestimmen. Nur nach benötigten Symbolen suchen (`rg`); kleine Dateiausschnitte lesen, unabhängige Prüfungen bündeln, Ausgaben begrenzen.
- Architektur schrittweise verbessern: Bei jeder Aufgabe kleine, sachlich zugehörige Teile glätten, Verantwortlichkeiten und DDD-Schichtengrenzen klären und bestehendes Verhalten durch passende Tests erhalten. Keine unabhängigen Großumbauten daraus ableiten.
- Bei jeder Änderung die Architektur **im betroffenen Ablauf** über die relevanten Schichten prüfen und lokale Verstöße korrigieren. Keine vollständige Projektprüfung für jede kleine UI-Änderung. Größere unabhängige Befunde mit Auswirkung benennen und separat behandeln.
- Bestehende Abstraktionen und gemeinsame Regeln wiederverwenden. Neue Ports/Module nur bei konkreter Verantwortung oder echter Test-/Plattformgrenze. Keine Schichten, Wrapper oder Aggregate allein um eines Musters willen.
- Logs müssen im jeweils bearbeiteten Ablauf geprüft und sauber ergänzt, korrigiert oder bereinigt werden. Protokolliere fachlich relevante Status- und Phasenwechsel, Fehler, Abbrüche sowie gebündelte Fortschrittsmeilensteine, wenn sie Stillstände oder Dauerprobleme erkennbar machen. Keine Einträge pro Schleifendurchlauf, Datei oder regulärem erfolgreichen Batch; keine redundanten Heartbeats oder Meldungen ohne Diagnosewert. Beginn/Abschluss mit Laufzeit nur für Operationen, deren Dauer für die Diagnose relevant ist. Ziel sind wenige, aussagekräftige Logs mit hohem Signal und geringer Laufzeit-/Speicherlast. Logging bleibt asynchron und datenschutzgerecht; keine Medieninhalte protokollieren. Details stehen in [Medienverarbeitung](docs/instructions/PROCESSING.md).
- Keine Delegation/Subagenten ohne ausdrücklichen Auftrag. Keine wiederholten Vollprüfungen oder Paketbauten nach unverändertem Code.
- Abschluss knapp: Ergebnis, tatsächlich ausgeführte Prüfungen und relevante Einschränkungen. Manuelle Sichtprüfung nur behaupten, wenn durchgeführt.

## Architektur und DDD
- Grobe Abhängigkeitsrichtung: Desktop → Application → Domain; Präsentation und Infrastruktur liegen außen.
- Zuständigkeiten, Ports, Datenflüsse und Abläufe stehen in der [Architekturdokumentation](docs/ARCHITECTURE.md). Bei Änderungen die passenden Abschnitte als Orientierung heranziehen und den tatsächlichen Quellstand prüfen.

## Unverzichtbarer Datenschutz und Datenbestand
- **Keine echte Benutzerbibliothek für Tests verwenden, verändern oder automatisch öffnen.** Ausschließlich RAM-/temporäre Fixtures; keine echten Mikrofone, Papierkorb- oder Preferences-Aktionen in Standardtests.
- Originalmedien grundsätzlich nur lesen. Nur ausdrücklich ausgelöste Import-, Aufnahme-, EXIF-, Papierkorb- und Verschiebeaktionen dürfen nach ihren jeweiligen Regeln schreiben. Import selbst löscht niemals Quellen.
- Keine fremden Dateien überschreiben/löschen, keine Symlinks verfolgen, keine Fehler still als leeren erfolgreichen Datenbestand behandeln. Bestätigte Teilerfolge erhalten und melden.
- Einzel-Medien-YAMLs halten essentielle, nicht aus Originalen rekonstruierbare Benutzerdaten. SQLite ist rekonstruierbare Projektion/Cache. Keine redundanten maßgeblichen Datenquellen oder Cache-Kaskaden; rekonstruierbare EXIF-/GPS-Daten nicht zusätzlich in YAML speichern.
- Dauerhafte Formatkompatibilität ab der eingefrorenen Basis vom 22.11.2026: [Datenverträge und Upgradeverfahren](docs/DATA_FORMATS.md) bei jeder Persistenzänderung lesen. Versionierte Fixtures und Baseline-Manifeste niemals verändern/ersetzen. Erweiterungen auf Datenverlust prüfen; neue Versionen nur mit neuen Fixtures und getestetem Upgradepfad aus allen unterstützten Ständen freigeben. `make check-formats` ausführen. Unbekannte Versionen/Felder niemals still überschreiben. Verworfene Prototypformate vor dieser Basis bleiben ausgeschlossen.

## Passende Anleitung gezielt lesen
| Aufgabe | Verbindliche Detailregeln |
| --- | --- |
| YAML, SQLite, Tags, Preferences, Neuaufbau | [Persistenz](docs/instructions/PERSISTENCE.md) |
| Import, Papierkorb, Datum, physisches Verschieben | [Dateioperationen](docs/instructions/MEDIA_OPERATIONS.md) |
| Queue, Audio, Aufnahme, Whisper, Geo, Worker | [Medienverarbeitung](docs/instructions/PROCESSING.md) |
| Raster, Baum, Dialoge, Theme, native Controls | [Oberfläche](docs/instructions/UI.md) |
| App-Bundle, Icon, Installation, Distribution | [Paketierung](docs/instructions/PACKAGING.md) |

Bei übergreifenden Änderungen mehrere passende Anleitungen lesen. Die Architekturdokumentation muss bei Codeänderungen in den betroffenen Bereichen auf Aktualität geprüft werden; eine vollständige Architektur- oder Reviewlektüre ist für unabhängige Änderungen nicht erforderlich. `docs/ARCHITECTURE_REVIEW.md` ist eine vertiefende Reviewreferenz, keine Implementierungsgarantie. Bei Widersprüchen gelten diese Arbeitsregeln und die aktuellen Detailanleitungen vor historischen Beschreibungen; explizite Benutzeraufträge haben Vorrang.

## Prüfungen nach Risiko
- **Nur Dokumentation:** Links, Widersprüche und `git diff --check` prüfen. Keine Rust-/nativen Tests und keinen App-Build allein wegen Prosa starten.
- **Kleine lokale UI-/Theme-Änderung:** Formatierung und vorhandene relevante UI-/Layouttests; keine Tests bloßer Konstanten oder Quelltextspiegelungen. Build/Codeprüfung nur soweit zur Änderung erforderlich.
- **Fachlogik/Anwendungsfall:** relevante Modul-/Crate-Tests; sinnvolle Regression für verändertes Verhalten. Bei Schicht-/Abhängigkeitsänderungen zusätzlich `make check-architecture`.
- **Speichern, Löschen, Verschieben, SQLite-Neuaufbau, Nebenläufigkeit oder Shutdown:** gezielte Fehler-/Abbruch-/Quellschutztests und vollständige Rust-Suite sowie Clippy. Betroffene native Tests bei Änderungen an nativen Verträgen/Playern/FFI ergänzen.
- **Release oder ausdrücklich vollständiger Review:** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo build --workspace`, `make check-architecture`; relevante native Prüfungen und Pakettests. Paketbau nur bei Release-/Paketauftrag oder geänderter Paketierung.
- Kern separat testbar halten: `cargo test -p photosuite-domain -p photosuite-application`. Native Prüfungen: `make test-audio`, `make test-video`, `make test-recorder`, `make test-menu`, `make test-icon` bzw. `make test-native`.
- Fehler erst verstehen, dann gezielt erneut prüfen. Bereits erfolgreiche Prüfungen nur bei neuen Änderungen oder offenen Risiken wiederholen. Umfang und ausgelassene relevante Prüfungen ehrlich nennen.

## Dokumentation aktuell halten
- Regeln am passenden bestehenden Ort korrigieren, keine chronologischen Anhänge oder widersprüchlichen Doppelregeln anhäufen. AGENTS.md bleibt ein kompakter Einstieg; Details nur in der passenden Anleitung.
- Die Architekturdokumentation unter [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) und [docs/architecture/](docs/architecture/) muss den aktuellen Quellstand und das tatsächliche Verhalten der Anwendung widerspiegeln. Bei jeder Codeänderung sind die betroffenen Architektur- und Ablaufdokumente auf Aktualität zu prüfen und bei Bedarf im selben Arbeitsgang anzupassen. Neue oder geänderte Abläufe, Domänenverantwortungen, Schichtengrenzen und Datenflüsse dürfen nicht dauerhaft undokumentiert bleiben. Aussagen anhand des aktuellen Codes prüfen; Dokumentation ist keine Implementierungsgarantie. Detailverträge bleiben in den jeweils verlinkten Anleitungen maßgeblich.
- README bleibt kurz und für GitHub-Besucher verständlich. Bei merklichen Funktions-/Bedienungsänderungen aktualisieren; Architektur- und Ablaufdokumente gemäß obiger Pflegepflicht für die betroffenen Änderungen aktualisieren.
- README samt Screenshots regelmäßig nach größeren sichtbaren Änderungen aktualisieren; Screenshots mit relativen GitHub-tauglichen Pfaden und ausschließlich Demodaten. **Screenshots sind derzeit auf Benutzerwunsch ausgesetzt** und erst nach neuer Freigabe zu erstellen.
- Neue Chats sollen Aufgabe, betroffene Anleitung, Code und Tests benötigen, nicht die gesamte Entwicklungsgeschichte. Offene wesentliche Einschränkungen am zuständigen Dokument festhalten, keine unnötige zweite Statusdatenbank anlegen.
