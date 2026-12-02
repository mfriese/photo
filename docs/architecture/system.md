# Systemaufbau und Verantwortlichkeiten

## Produktgrenze

PhotoSuite ist eine lokale Desktopanwendung zur Erkundung und Organisation einer dateibasierten Foto- und Mediensammlung. Sie kombiniert eine Galerie für Fotos und Videos mit Audio-Diary, gesprochenen Fotokommentaren, Tags, Ortsnavigation und lokaler Transkription. Die aktuelle Präsentation verwendet Rust und egui/eframe; native Menüs, Audio-/Videowiedergabe und Teile der Medienverarbeitung werden über Plattformadapter angebunden.

Die Sammlung bleibt in gewöhnlichen Verzeichnissen zugänglich. Originalmedien werden bei Anzeige, Scan und Verarbeitung grundsätzlich gelesen. Spezielle Schreibaktionen sind getrennte, fachlich ausgelöste Abläufe wie Import, Audioaufnahme, optionale EXIF-Drehung, bestätigtes Entfernen oder Verschieben.

## Laufzeitbausteine

| Baustein | Aufgabe | Quellbereich |
| --- | --- | --- |
| Präsentation | Eingaben aufnehmen, Ansichten rendern und flüchtigen Darstellungszustand halten | `src/presentation/`, `src/presentation.rs` |
| Anwendung | Nutzerabläufe koordinieren, Sitzungen halten, Arbeit planen und Ports verwenden | `crates/application/src/` |
| Domäne | Medienidentitäten, Zeitwerte, Tags, Kommentare, Diary und fachliche Regeln validieren | `crates/domain/src/` |
| Adapter und Infrastruktur | Dateisystem, YAML, SQLite, EXIF, Decoder, native Player, Aufnahme und Whisper anbinden | `src/` außer Präsentation |
| Composition Root | Konkrete Adapter erzeugen, Ports injizieren und die Desktopanwendung starten | `src/main.rs` |

Vorgesehene Abhängigkeit: **Desktop/Adapter → Application → Domain**. Die Domain kennt weder UI noch Dateisystem oder Persistenz. Application kennt fachliche Ports und Sitzungen, aber keine konkreten Infrastrukturtypen. `main` verbindet konkrete Adapter mit den Anwendungsdiensten. Die Darstellungslogik soll keine mehrstufigen Speicher- oder Verarbeitungsabläufe eigenständig orchestrieren.

## Grober Komponentenfluss

```mermaid
flowchart TD
    User["Nutzeraktion"] --> UI["Präsentation"]
    UI --> App["Anwendungsablauf und Sitzung"]
    App --> Domain["Fachliche Regeln"]
    App --> Ports["Anwendungsports"]
    Ports --> Adapters["Datei-, Datenbank- und Plattformadapter"]
    Adapters --> Files["Bibliothek und lokale Daten"]
    Main["Composition Root: main"] -. "verdrahtet" .-> App
    Main -. "injiziert" .-> Adapters
```

Das Diagramm zeigt eine konzeptionelle Richtung, keine vollständige Aufrufkette. Ein konkreter Ablauf kann mehrere Anwendungssitzungen und Adapter nutzen.

## Zustände und Datenablage

- **Originalmedien** sind die maßgeblichen Bild-, Video- und Audiodateien. Anzeige und Scan lesen sie; Änderungen erfolgen nur in ausdrücklich gestarteten Abläufen.
- **Medien-YAMLs** (`yaml/Jahr/Monat/<Medium>.yaml`, Version 3) sind aktiv und maßgeblich für Tags, Kommentarverweise, Datumskorrekturen, Transkripte und Transkriptionsfehler. Diese Daten lassen sich nicht vollständig aus Originalen rekonstruieren.
- **`yaml/library.sqlite`** (Schema 4) ist aktiv und vollständig neu aufbaubar. `media`/`collection_inventory` halten Medienindex und Startsnapshot; `media_tags`, `audio_comments`, `media_geo`, `audio_durations` und `transcription_jobs` sind Such-/Arbeitsprojektionen. `index_state` verwaltet Revisionen. Keine dieser Tabellen ist alleinige Quelle für essentielle Benutzerdaten.
- **`yaml/settings.yaml`** ist aktiv für bibliotheksbezogene Einstellungen und Tastenkürzel. Der Bibliotheks-Locator sowie globale Transkriptions- und Geodatenoptionen liegen außerhalb der Sammlung in macOS-Preferences-Dateien.
- **`yaml/runtime.yaml`** (Version 2) speichert Transkriptionsmodus und Fortschritt der täglichen Wartungsrotation.
- **`yaml/diagnostics.log`** ist aktiv für Laufzeitdiagnosen und als FIFO-Puffer auf 50 MiB begrenzt. Es ist kein Ergebnislog der Queue.
- **GeoNames-SQLite und Whisper-Modelle** sind gemeinsam genutzte, rekonstruierbare lokale Ressourcen.

Die genauen Feldverträge, Versionen, Upgradegrenzen und Fehlerregeln stehen in [Datenverträgen](../DATA_FORMATS.md) und [Persistenz](../instructions/PERSISTENCE.md). Diese Übersicht beschreibt Zweck und aktuelle Verwendung, nicht jedes Feld.

| SQLite-Tabelle | Aufbau und Zweck im aktuellen Betrieb |
| --- | --- |
| `media` | Ein Eintrag je Medienpfad: Typ, YAML-Pfad, Aufnahme- und Referenzzeit. Aktiver Galerie-/Suchindex. |
| `collection_inventory`, `collection_inventory_state` | Letzter vollständig bestätigter Dateisystembestand samt Scanzeit. Aktiver, vorläufiger Warmstartcache. |
| `media_tags` | Medienpfad plus Tagname. Aktiver Filterindex; Quelle ist die Medien-YAML. |
| `audio_comments` | Kommentar-ID mit Foto- und Audiopfad. Aktiver Zuordnungsindex; Quelle ist die Foto-YAML. |
| `media_geo` | GPS-Prüfstatus, Koordinaten und nächste Ortszuordnung. Aktiver, rekonstruierbarer Geo-Index. |
| `audio_durations`, `audio_verifications` | Gemessene Dauern je Mediendatei und letzter Jahresabgleich. Aktiv für Audioleisten und Wartung. |
| `transcription_jobs` | Queue-Status, Quellenstand und Fehler je Transkriptionsquelle. Aktiver Queue-/Suchindex; Transkript und Fehlerquelle bleiben in Medien-YAML. |
| `media_association_stage` | Prüfstempel und abgeleitete Zuordnungen je Medien-YAML. Zwischenspeicher für fortsetzbare Batches. |
| `index_state` | Instanz-ID und Änderungsrevisionen der Projektionen. Aktiv für Revisionsschutz und konkurrierende Schreibvorgänge. |

Views wie `media_overview`, `geo_overview`, `transcription_overview` und `tags` sind abgeleitete Lesesichten, keine zusätzlichen Speicherquellen.

## Hintergrundarbeit

Scans, Medienprobes, Datenbankpflege, Downloads und Inferenz laufen über Anwendungssitzungen und begrenzte Ereigniskanäle im Hintergrund. Die App koordiniert Audioindex, Orte und Transkription seriell nach Bereitschaft. Die Tageswartung plant getrennte Aktualisierungen anhand des gespeicherten Fortschritts. Bibliothekswechsel und Abbruch trennen alte Ergebnisse von der aktuellen Sitzung.

Die konkreten Regeln für Abbruch, Shutdown, Priorität und Ressourcenfreigabe stehen in [Medienverarbeitung](../instructions/PROCESSING.md).

## Architekturgrenzen

- Fachliche Identitäten und Invarianten gehören in die Domain; sie hängt nicht von UI, Persistenz oder Betriebssystemzugriff ab.
- Orchestrierung und sitzungsgebundener Ablauf gehören in Application. Dort definierte Ports abstrahieren technische Grenzen, konkrete Adapter bleiben außen.
- Konkrete Produktionsadapter werden im Composition Root `main` erzeugt und injiziert; UI und Adapter erzeugen nicht verdeckt weitere Produktionsimplementierungen.
- Präsentation sammelt Eingaben, hält Darstellungszustand und stellt Resultate dar. Mehrstufige fachliche Abläufe und Speicherregeln gehören in Anwendungsdienste.
- Persistenz, Betriebssystemzugriff und Codecs gehören in äußere Adapter.
- Fachliche Eingaben werden an den Grenzen validiert; einfache technische Snapshots müssen nicht zu fachlichen Objekten gemacht werden.
- Hintergrundarbeit braucht begrenzte Kommunikation, sichtbare Ergebnisse und Fehler, kooperative Abbruchwege sowie Schutz vor Ergebnissen aus einer älteren Bibliothekssitzung. Lange Scans und Decodierung laufen nicht im UI-Thread.
- Abgeleitete Daten müssen aus maßgeblichen Quellen wiederherstellbar bleiben.
- Bibliotheksfehler dürfen nicht als leere erfolgreiche Sammlung dargestellt werden.

Diese Grenzen sind Ziel und Arbeitsregeln. Bei einer konkreten Änderung ist der aktuelle Code zu prüfen; frühere Architekturreviews beweisen nicht, dass jede Grenze überall schon umgesetzt ist.
