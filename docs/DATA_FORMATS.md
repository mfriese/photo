# Dauerhafte Datenverträge

Stand der ersten eingefrorenen Basis: 22. November 2026. Diese Zusage beginnt bei den heute gültigen Formaten; frühere verworfene Prototypen sind nicht eingeschlossen.

## Versionsregister

| Format | Version | Maßgeblich | Referenzen |
| --- | --- | --- | --- |
| App-Importbeleg | 1 | Dauerhafte Transferidentität und Veröffentlichungsbeleg pro UUID | `tests/fixtures/formats/app-import/v1/` |
| Medien-YAML | 3 | Tags, Kommentar-UUID/Audiopfad, Datumskorrektur, Transkript mit Segmenten und Quellenstand, Fehlermarker | `tests/fixtures/formats/media/v3/` |
| Bibliothekseinstellungen | 1 | Einstellungen und Tastenkürzel | `tests/fixtures/formats/settings/v1/` |
| Betriebszustand | 2 (Upgrade aus 1) | Transkriptionsmodus und letzter Lauf der Tageswartung | `tests/fixtures/formats/runtime/v1/`, `tests/fixtures/formats/runtime/v2/` |
| Lokaler Bibliotheks-Locator | 1 | letzte Bibliothek, optionale Historie | `tests/fixtures/formats/locator/v1/` |
| Globale Transkriptionseinstellungen | 1 | Modell und Sprache | `tests/fixtures/formats/transcription/v1/` |
| Globale Geodateneinstellungen | 1 | Aktivierung und optionale SHA-256 | `tests/fixtures/formats/geodata/v1/` |
| Bibliotheksindex SQLite | 4 (Upgrade aus 2 und 3) | Rekonstruierbare Projektionen, bestätigtes Medieninventar und Zwischenstand der Medienzuordnungen | `src/library_db.rs` |

Originalmedien werden durch Formatupgrades niemals verändert. SQLite und heruntergeladene Modelle/Geo-Daten sind rekonstruierbar und keine zusätzliche maßgebliche Quelle. Ein Schemawechsel muss den Index aus den erhaltenen Quellen neu aufbauen können; ein inkompatibler Index darf nicht mit erfolgreichem leeren Bestand verwechselt werden.

## Unveränderliche Historie und Prüfungen

Die Fixtures sind synthetisch, enthalten keine echten Bibliotheksdaten und werden ausschließlich in temporäre Verzeichnisse kopiert. Jedes `baseline-*.json` versiegelt die jeweils neu eingeführten Referenzbytes mit SHA-256. Bestehende versionierte Fixtures und bestehende Baseline-Manifeste niemals ersetzen, normalisieren oder nach einem fehlschlagenden Test neu erzeugen. Zusätzliche Fälle sind erlaubt, bestehende müssen erhalten bleiben. Für neue Versionen neue Verzeichnisse und zusätzliche Manifeste anlegen.

`make check-formats` prüft die versiegelten Bytes und führt die `frozen_`-Kompatibilitätstests aus. Diese Tests gehören auch zur normalen Rust-Suite. Sie verwenden Produktionsleser; Medien, Settings und Runtime werden zusätzlich semantisch nach erneutem Schreiben verglichen. XML-/YAML-Whitespace ist kein Formatvertrag, die Referenzdateien selbst bleiben dennoch bytegenau unverändert. Bestehende Fehler-, Revisions-, Symlink- und Wiederaufbautests bleiben verbindlich.

## Verfahren für jede Erweiterung

1. Betroffenes Format und alle bisherigen Versionen im Register bestimmen. Feldbedeutung, Pfadidentität, Einheiten, optionale Werte und Defaultregeln dürfen nicht umgedeutet werden.
2. Bei unbekannten Feldern lehnen heutige Leser die Datei absichtlich ab. Deshalb benötigen auch additive persistierte Felder eine neue Version, sofern ältere Programme sie beim Schreiben verlieren könnten. Unbekannte Versionen/Felder ablehnen und Quelldatei erhalten. Kein stilles Zurücksetzen auf Defaults.
3. Neue Version mit minimalen und vollständig belegten Fixtures ergänzen. Für jeden historischen Ausgangsstand einen Test hinzufügen: alter Leserstand → Upgrade → aktueller Leser → Speichern → erneut Lesen. Alle essentiellen Werte und Beziehungen erhalten; wiederholtes Upgrade bleibt wirkungslos.
4. Vor Freigabe einen expliziten, versionierten Upgradeplan dokumentieren: Quell-/Zielversion, Defaults, Validierung, Konfliktbehandlung, Platzbedarf, Sicherung, Abbruch und Wiederaufnahme. Erst validieren und sichern, dann atomar und revisionsgeprüft veröffentlichen; Index erst anschließend aktualisieren. Ein Fehler darf den letzten gültigen Stand nicht zerstören.
5. Historische Fixtures müssen dauerhaft über den unterstützten Upgradepfad lesbar bleiben. Downgrades sind nicht zugesagt: ältere Programme müssen neuere Daten sicher ablehnen. Kein Upgradepfad ohne Tests und keinen Versionswechsel ohne neue Fixtures freigeben.

### Betriebszustand runtime.yaml: Version 1 → 2

Version 2 ergänzt `maintenance` und erhält `transcription.mode` unverändert. Beim Upgrade aus Version 1 ist der Wartungsstand leer. Die Migration wird beim nächsten Speichern über denselben revisionsgeprüften atomaren Schreibpfad ausgeführt; Lesen allein ändert die Datei nicht. Unbekannte Versionen oder Felder werden abgelehnt und erhalten.

Das Formatmodell definiert letzten Schritt, Zustand (`running`, `completed` oder `failed`), Beginn, Ende und geprüfte Dateianzahl. Es modelliert die Rotation Inventar → Audioinventar → Dauern → Zuordnungen → GPS → Ortsauflösung → Transkriptionskandidaten: höchstens ein neuer Schritt pro UTC-Kalendertag; unterbrochene Schritte können sofort fortgesetzt werden. Die App speichert `running` vor Beginn, `completed` oder `failed` nach Ende. Eine Unterbrechung lässt `running` bestehen. Änderungen am Transkriptionsmodus erhalten den Wartungsstand. V1/V2-Fixtures und Baseline-Manifeste bleiben unverändert.

## SQLite nach einer Quellformatmigration

Nach einer Migration maßgeblicher YAML-Daten wird SQLite aus den migrierten Quellen neu aufgebaut, nicht parallel fachlich migriert. Sonst entstehen zwei konkurrierende fachliche Upgradepfade. Den Neubau getrennt vorbereiten, Vollständigkeit und Beziehungen prüfen und erst dann veröffentlichen. Quellenrevisionen gegen Änderungen während des Aufbaus prüfen. Bei Abbruch/Fehler den bisherigen Index und alle Quellen erhalten; den alten Index nach erfolgreicher Quellmigration nicht als aktuellen Stand ausgeben. Wiedereinstieg muss den erforderlichen Neubau erkennen und fortsetzen/neu starten können. Veröffentlichung und Wiederaufnahme sind bei der ersten echten Migration durch Fehler-/Abbruchtests abzusichern.

Eine reine Änderung am SQLite-Schema ohne Quellformat-/Bedeutungsänderung darf einen separaten technischen, transaktionalen Schemaschritt erhalten. Dieser benötigt eigene Tests und darf niemals essentielle Daten ausschließlich in SQLite voraussetzen. Falls das Schema nicht sicher überführt werden kann, Quellen erhalten und einen kontrollierten Neubau anbieten. Das gilt ebenso für den separat rekonstruierbaren GeoNames-Index.

### Entscheidung je Tabelle

Bei jeder SQLite-Änderung betroffene Tabellen und ihre Indizes, Fremdschlüssel und abhängigen Projektionen explizit bestimmen. Kleine rein technische Änderungen (z. B. zusätzlicher Index oder eine aus vorhandenen Werten eindeutig befüllbare Spalte) dürfen gezielt per versioniertem SQL-Schritt migriert werden. Nur abgeleitete Tabellen mit geänderter Berechnungslogik dürfen gezielt neu aufgebaut werden, sofern ihre Abhängigkeiten ebenfalls konsistent aktualisiert werden. Eine fachliche Quellformatmigration löst weiterhin den vollständigen Bibliotheksindex-Neuaufbau aus.

Eine gemeinsame Datenbank-Schemaversion ordnet die technischen Schritte; nicht vorsorglich voneinander unabhängige Versionszähler je Tabelle einführen. Tabellenbezogene Schritte in einer definierten Reihenfolge und transaktional veröffentlichen. Fixtures der alten Schemastände, Schema-/Inhaltstests sowie Fehler-/Rollbacktests vor Freigabe ergänzen. Unbeteiligte Tabellen dürfen ihre Daten behalten; bestätigte, nicht rekonstruierbare Benutzerdaten dürfen niemals in solche Migrationen verlagert werden. Nach Abbruch entweder alter konsistenter Stand oder vollständig neuer Stand, kein Mischzustand.

SQLite-Schema 2 → 3 ergänzt `collection_inventory` und `collection_inventory_state` atomar. Der Upgradepfad erhält alle vorhandenen Tabellen und Daten; er behauptet keinen vollständigen alten Bestand. Bis zum ersten vollständigen, fehlerfreien Scan dient `media` nur als vorläufiger Startcache. Der vollständige Snapshot wird danach in einer Transaktion ersetzt. Abgebrochene oder fehlerhafte Scans veröffentlichen keinen neuen Snapshot.

SQLite-Schema 3 → 4 ergänzt transaktional `media_association_stage`. Der Upgradepfad aus Schema 2 legt zusätzlich die Inventartabellen an. Beide Pfade erhalten bestehende Daten. Der [Schema-3-Stand](../tests/fixtures/formats/sqlite/v3/library.sql) dient als eingefrorene Upgrade-Fixture. Die Tabelle enthält ausschließlich abgeleitete Tags, Kommentarverweise, Datum und den Quellstempel. Nach vollständiger Veröffentlichung wird sie geleert. YAML-Versionen und eingefrorene Fixtures bleiben unverändert. Ältere App-Versionen können für SQLite einen Neuaufbau benötigen.

Im bestehenden Geo-Cache kennzeichnet `dataset_sha256` mit leerer `place_id` eine abgeschlossene Suche ohne Treffer für diesen Ortskatalog. Ein leerer Datensatzstempel kennzeichnet eine offene Suche. Die SQLite-Schemaversion bleibt unverändert.

## App-Importbelege v1

Neue, unabhängige Transferbelege unter `yaml/app-import/<uuid>.yaml` verändern bestehende Medien-YAMLs und SQLite nicht. Fehlender Beleg bedeutet bisher keine Reservierung; unbekannte Versionen werden abgelehnt. Übergang reserviert → abgeschlossen erfolgt revisionsgeprüft; abgeschlossene Belege bleiben Importhistorie. Kopplung und Integrationsregeln: [App-Importvertrag](architecture/app-import-protocol.md).
