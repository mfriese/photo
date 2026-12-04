# PhotoSuite – Architektur

**Stand:** 2. Dezember 2026 · **Zweck:** Kurzer Wegweiser zu Zuständigkeiten, Abläufen und Daten · **Quelle:** Aktueller Code; verbindliche Datenverträge und Arbeitsregeln sind separat verlinkt.

## Inhaltsverzeichnis

- [System und Schichten](#system-und-schichten)
- [Bibliothek und Medien](#bibliothek-und-medien)
- [Import und Organisation](#import-und-organisation)
- [Audio-Diary und Fotokommentare](#audio-diary-und-fotokommentare)
- [Hintergrundarbeit, Queue und Log](#hintergrundarbeit-queue-und-log)
- [Abläufe](#abläufe)
- [Datenhaltung und tatsächliche Nutzung](#datenhaltung-und-tatsächliche-nutzung)
- [Code und Fehlersuche](#code-und-fehlersuche)
- [Dokumentation pflegen](#dokumentation-pflegen)

## System und Schichten

Die Desktop-App nimmt Eingaben an und zeigt Ergebnisse. Die Application koordiniert Abläufe über Ports; die Domain enthält fachliche Regeln. Dateisystem, SQLite und native Medienfunktionen sind äußere Adapter.

```mermaid
flowchart TD
    UI[Präsentation] --> App[Application: Abläufe und Sitzungen]
    App --> Domain[Domain: Regeln und Modelle]
    App --> Ports[Ports]
    Ports --> Adapters[Datei-, Datenbank- und Plattformadapter]
    Main[main.rs] -. verdrahtet .-> App
```

Details: [Systemaufbau und Verantwortlichkeiten](architecture/system.md).

## Bibliothek und Medien

Eine Bibliothek ist ein Ordnerbaum mit Originalmedien und zugehörigen Metadaten. Die Galerie lädt den bestätigten Index vorläufig und gleicht ihn im Hintergrund mit dem Dateisystem ab. Filter und Navigation arbeiten auf diesem Bibliotheksmodell.

Details: [Bibliothek und Medien](architecture/library-and-media.md).

## Import und Organisation

Import, App Import, Tags, Duplikatprüfung, Datumsänderung und Entfernen sind getrennte, explizite Abläufe. App Import betreibt einen auf die WLAN-Sitzung begrenzten HTTP-Verbindungstest. Originaldateien bleiben bei Anzeige und Scan unverändert.

Details: [Import, Bearbeitung und Organisation](architecture/import-and-organization.md); verbindliche Dateioperationen: [Anleitung](instructions/MEDIA_OPERATIONS.md).

## Audio-Diary und Fotokommentare

Audio-Diary und Fotokommentare verwenden dieselben Medien- und Wiedergabegrundlagen. Kommentarzuordnungen und Transkripte gehören zum betroffenen Fotoeintrag; Audio bleibt eine eigene Mediendatei.

Details: [Audio-Diary und Fotokommentare](architecture/audio-diary-and-comments.md); Bedienregeln: [Medienverarbeitung](instructions/PROCESSING.md).

## Hintergrundarbeit, Queue und Log

Die Anwendung koordiniert Inventar, Indexpflege, Orte und Transkription. Nach dem Schnellstart aktualisiert die Tageswartung einen Bereich pro UTC-Tag in fester Rotation. Ihr Fortschritt liegt in `runtime.yaml`. Manuelle Wiederholungen laufen über eine eigene In-Memory-Queue. Die Übersicht zeigt Fortschritt, Status und Aktionen in einer Zeile pro Schritt. Das Ergebnislog zeigt Status, Kategorien und Transkripttext für die aktuelle Bibliothekssitzung; `diagnostics.log` bleibt ein separater, begrenzter Diagnosepuffer.

Details: [Hintergrundverarbeitung und Orte](architecture/background-processing-and-places.md); Regeln zu Queue, Abbruch und Logs: [Medienverarbeitung](instructions/PROCESSING.md).

## Abläufe

Die Übersichten zeigen die wichtigsten Wege durch mehrere Bereiche: Bibliothek öffnen, Galerie filtern, importieren, kommentieren, warten und Datum korrigieren.

Details: [Zentrale Abläufe](architecture/workflows.md).

## Datenhaltung und tatsächliche Nutzung

| Datei / Format | Zweck und aktuelle Verwendung |
| --- | --- |
| Originalmedien | Maßgebliche Bild-, Video- und Audiodaten; werden beim Anzeigen und Scannen gelesen. |
| `yaml/Jahr/Monat/<Medium>.yaml` | Aktiv genutzt. Maßgebliche, nicht rekonstruierbare Metadaten: Tags, Kommentarverweise, Datumskorrektur, Transkripte und Transkriptionsfehler. |
| `yaml/library.sqlite` | Aktiv genutzt, Schema 4. Rekonstruierbarer Index mit Zwischenstand für Medienzuordnungen und Cache für Medien, Inventar, Tags, Orte, Kommentare, Audiodauern und Transkriptionsaufträge. Kein alleiniger Speicher wichtiger Nutzerdaten. |
| `yaml/settings.yaml` | Aktiv genutzt. Bibliotheksbezogene Einstellungen und Tastenkürzel. |
| `yaml/runtime.yaml` | Version 2 speichert Transkriptionsmodus und letzten Lauf der Tageswartung. |
| `yaml/diagnostics.log` | Aktiv genutzt für Laufzeitdiagnosen; separater FIFO-Puffer, maximal 50 MiB. |
| `~/Library/Preferences/de.photosuite.PhotoSuite.library.plist` | Aktiv genutzt auf macOS für zuletzt geöffnete Bibliotheken; liegt außerhalb der Sammlung. |
| Globale `.plist`-Dateien und GeoNames-SQLite | Aktiv genutzt für globale Modell-/Geodaten-Einstellungen und den gemeinsam verwendeten Ortskatalog. |

Die Formatverträge, Versionen, Fixtures und Upgrades stehen in [Dauerhafte Datenverträge](DATA_FORMATS.md). Speicherregeln und Rekonstruktion: [Persistenz](instructions/PERSISTENCE.md). Nicht jede YAML-Datei ist ein Nutzdatenformat: `diagnostics.log` ist ein begrenztes Textlog; `runtime.yaml` enthält teilweise noch nicht genutzte Felder.

## Code und Fehlersuche

| Gesuchtes Verhalten | Einstieg |
| --- | --- |
| Fachregel oder Medienidentität | `crates/domain/src/` |
| Ablauf, Queue oder Sitzung | `crates/application/src/` |
| Anzeige und Eingaben | `src/presentation/`, `src/`-UI-Module |
| Datei-/SQLite-/Plattformzugriff | Adapter in `src/`, verdrahtet in `src/main.rs` |
| Datenverlust, falscher Cache oder Migration | [Datenhaltung](#datenhaltung-und-tatsächliche-nutzung) → [Datenverträge](DATA_FORMATS.md) → [Persistenzregeln](instructions/PERSISTENCE.md) |
| Hängende oder fehlgeschlagene Hintergrundarbeit | [Queue-Überblick](#hintergrundarbeit-queue-und-log) → [Ablaufdetails](architecture/background-processing-and-places.md) → [Medienverarbeitung](instructions/PROCESSING.md) |

Die Übersicht benennt Zuständigkeiten; für konkrete Fehler sind Quellcode und passende Tests maßgeblich.

## Dokumentation pflegen

Diese Datei ist der Architektur-Einstieg. Die Kapitel verlinken gezielte Details; Datenverträge und Arbeitsregeln bleiben an ihren Fachorten. Änderungen am Code erfordern eine Aktualisierung des betroffenen Überblicks und Detailkapitels. Bei Widersprüchen gilt der aktuelle Code.
