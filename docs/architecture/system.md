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

- **Originalmedien** sind die Bild-, Video- und Audiodateien der Bibliothek. Sie bleiben lesbare Quelldateien; ihre Umbenennung oder Entfernung ist nur in ausdrücklich gestarteten Abläufen erlaubt.
- **Einzelmedien-YAMLs** halten essentielle, nicht aus den Originalen rekonstruierbare Informationen, insbesondere Tags, Fotokommentarzuordnungen und Transkripte.
- **SQLite** ist eine abgeleitete, neu aufbaubare Projektion für Such- und Arbeitsdaten. Sie ist keine zweite maßgebliche Quelle für Nutzdaten.
- **Einstellungen** sind teils bibliotheksbezogen, teils appweit. Preferences merken unter anderem Startbibliothek und globale Modellwahl; bibliotheksbezogene Einstellungen liegen bei der jeweiligen Sammlung.
- **Ortsdaten und Whisper-Modelle** sind gemeinsam genutzte lokale Ressourcen außerhalb einzelner Medienverzeichnisse.

Die genauen Versionen, Pfade, Upgradegrenzen und Fehlerregeln stehen in [Datenverträgen](../DATA_FORMATS.md) und [Persistenz](../instructions/PERSISTENCE.md). Diese Übersicht fasst die Rollen zusammen und ersetzt sie nicht.

## Hintergrundarbeit

Scans, Medienprobes, Datenbankpflege, Downloads und Inferenz laufen über Anwendungssitzungen und begrenzte Ereigniskanäle im Hintergrund. Die Präsentation fragt Sitzungszustand ab und zeigt Fortschritt, Warnungen und Fehler. Bibliothekswechsel und Abbruch müssen alte Ergebnisse von der aktuellen Bibliothekssitzung trennen. Wartungsphasen koordinieren gemeinsame Ressourcen; sichtbares Laden eines Mediums bleibt davon ein eigener interaktiver Vorgang.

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
