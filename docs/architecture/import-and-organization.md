# Import, Bearbeitung und Organisation

## Fachlicher Zweck

Dieser Bereich bringt neue Medien kontrolliert in eine Bibliothek und verwaltet ihre Zuordnungen, ohne die Quellbibliothek oder Originale unbeabsichtigt zu verändern. Dazu gehören Import, Tags, Duplikatprüfung, Datumsänderung, optionale physische Ablage und bestätigtes Entfernen.

## Import

Der Importablauf erstellt zunächst einen Plan beziehungsweise Prüflauf und verarbeitet danach Dateien einzeln. Die Application entscheidet Namens- und Kollisionsregeln, Zielstruktur, Tagzuweisungen und Berichte. Ein `ImportAdapter` übernimmt technische Prüfungen, Zeitermittlung, Bytevergleich und verifizierte Kopie. Die Oberfläche zeigt Testlauf und Import in einer separaten Ergebnistabelle. Bei aktivierter Quellenbereinigung übergibt die Importsitzung nach dem Lauf ausschließlich erfolgreich kopierte Dateien ohne Tagfehler an die separate geprüfte und bestätigte Papierkorbaktion. Tagindexfehler werden als Teilergebnis sichtbar, während die maßgeblichen Medien-YAMLs erhalten bleiben.

Quellbereiche: `crates/application/src/import.rs`, `import_session.rs`, `import_cleanup.rs`; Adapter/UI: `src/import_fs.rs`, `src/import_ui.rs`, `src/import_cleanup_fs.rs`.

## App Import

File → App Import startet eine temporäre lokale Verbindungssitzung für die geöffnete Bibliothek. Application verwaltet Start, Status, letzte erfolgreiche Anfrage und kooperativen Shutdown über den ConnectionService-Port. Der macOS-Adapter erkennt die aktive WLAN-Schnittstelle mit lokaler IPv4, bindet einen automatisch vergebenen Port an deren Adresse und Schnittstelle und akzeptiert ausschließlich Peers desselben IPv4-Subnetzes. Axum und Tokio laufen in einem dedizierten Worker; bei Netzwechsel, Fensterende, Bibliothekswechsel oder Programmende wird der Dienst beendet und der Worker abgeholt. Die Desktop-UI generiert die QR-Matrix aus der URL mit `qrcode`; die URL funktioniert direkt im Smartphone-Browser.

Aktueller Vertrag: `GET /api/v1/ping` antwortet mit HTTP 200 und dem Klartext `pong`. Alle Sitzungsdaten bleiben im Arbeitsspeicher; der Endpunkt hat keinen Medien-, Datei- oder Bibliothekszugriff. Es gibt keine Portfreigabe am Router, keine Datenannahme und keine Kopplung in dieser Ausbaustufe. Die IP- und Subnetzprüfung begrenzt den Dienst auf das lokale WLAN-Segment; geroutete/NAT-Anfragen, die als lokale Peers erscheinen, können ohne authentifizierte Kopplung nicht eindeutig unterschieden werden. Geräteisolation im WLAN oder die macOS-Netzwerkfreigabe kann die Verbindung verhindern.

Quellbereiche: `crates/application/src/app_import.rs`, `src/app_import_server.rs`, `src/app_import_ui.rs`, `native/app_import.m`.

## Tags und Organisation

Tags verbinden einen fachlichen Namen mit relativen Medienpfaden. Die Domain validiert Namen und Dateireferenzen und bietet Filterauswahl. Application-Sitzungen koordinieren Katalog, Laden, Aktualisieren und Schreiben. Einzel-YAMLs sind die maßgebliche Quelle; SQLite kann für schnelle Abfragen als Projektion dienen.

Einige Tags werden aus Kommentaren oder Audioordnern abgeleitet. Diese Ableitungen müssen vollständige beziehungsweise unvollständige Scans berücksichtigen, damit ein unvollständiger Scan nicht fälschlich Zuordnungen löscht. Quellbereiche: `crates/domain/src/tags.rs`, `crates/application/src/organization/`, `src/tag_store.rs`.

## Duplikate und Entfernen

Die Duplikatsuche ist ein eigener Prüf- und Bestätigungsablauf. Die Anwendung ermittelt Kandidaten über einen Adapter; die Entfernung führt eine erneute Prüfung und einen ausdrücklich bestätigten Papierkorbschritt aus. Importbereinigung und Entfernen bereits verwalteter Medien sind verwandte, aber getrennte Abläufe.

Quellbereiche: `crates/application/src/duplicates.rs`, `duplicate_review.rs`, `media_trash.rs`, `import_cleanup.rs`; Adapter/UI: `src/duplicates_fs.rs`, `src/duplicates_ui.rs`, `src/media_trash_fs.rs`.

## Datum korrigieren

Die Datumsänderung aktualisiert die logische Zuordnung in der Medienverwaltung. Physisches Verschieben und Umbenennen ist eine separate, optionale Aktion mit eigener Kollisions- und Quellschutzprüfung. Nach einer Änderung werden abhängige Ansichten und Kommentarzeitbezüge aktualisiert. Fachliche Zeitregeln liegen in Domain/Application; EXIF- und Dateioperationen bleiben Adapteraufgaben.

Quellbereiche: `crates/application/src/date_correction.rs`, `media_dates.rs`, `src/date_correction_fs.rs`, `src/file_dates_fs.rs`.

## Weiterführende Regeln

- Verbindliche Einzelheiten: [Dateioperationen](../instructions/MEDIA_OPERATIONS.md)
- Datenquellen und Schreibverträge: [Datenverträge](../DATA_FORMATS.md), [Persistenz](../instructions/PERSISTENCE.md)
- UI-Abläufe: [Oberfläche](../instructions/UI.md)
