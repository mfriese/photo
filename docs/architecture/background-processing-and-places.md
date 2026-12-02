# Hintergrundverarbeitung und Orte

## Zweck

Hintergrundverarbeitung bereitet abgeleitete Informationen für Bedienung und Suche vor. Sie umfasst Audioinventar und -dauern, Medienzuordnungen, Jahreslisten, Ortsauflösung aus GPS-Daten und Transkription. Diese Arbeit greift auf gemeinsame Ressourcen wie SQLite, Audioadapter und Whisper-Modelle zu und wird deshalb durch Application-Sitzungen koordiniert.

Das initiale Medieninventar ist ein eigener Collection-Worker und blockiert den App-Start nicht. Ein bestätigter SQLite-Snapshot steht sofort als vorläufige Galerie bereit; sowohl Cache als auch Partitionenscan liefern Medien in höchstens 128er-Batches, damit kein Gesamtbestand in einem UI-Frame verarbeitet wird. Jahresordner und Einträge werden in absteigender Pfadreihenfolge direkt in die Galerie übernommen; es gibt keine globale Sortierung oder wiederholte Volliteration der gesamten Bibliothek pro Frame. Ein eigener Worker erhält begrenzte Medienpakete, bereitet Transkriptionskandidaten und Fotoliste für GPS vor und veröffentlicht sie erst nach vollständigem Scan. Fortschritt erscheint beim Queue-Schritt „Planung“; die UI wartet nicht synchron auf diesen Gesamtdurchlauf. Tag- und Ortsoptionen werden gebündelt erneuert; die Ortsprojektion wird nach Abschluss der Geo-Prüfung aktualisiert, nicht für jede eingehende Mediencharge. Das Schreiben des bestätigten Snapshots wird als eigene Phase angezeigt. Nur ein vollständiger Scan ohne Lesefehler ersetzt den Snapshot. Die vorhandenen acht Wartungsschritte bleiben davon getrennt; ihre Folgeschritte warten auf das vollständige Inventar.

## Wartungsablauf

Die zentrale `processing::advance_with_audio`-Koordination gibt Arbeit schrittweise frei. Sie berücksichtigt unter anderem: Bibliothek geöffnet, Inventar vollständig, Indexpflege, Kommentarzuordnungen geladen, Metadatenänderungen abgeschlossen, Audioaktivität, Wartungsmodus, GPS-Fortschritt und Modellverfügbarkeit. Die schreibenden Audio-Wartungsschritte beginnen erst, wenn der vollständige Medienpfadsnapshot in SQLite veröffentlicht wurde. Damit konkurriert der Abgleich der Audio-Projektion nicht mit der großen Inventartransaktion. Danach läuft die Wartung im Wesentlichen seriell: Audioaufbau, Orts-/GPS-Arbeit und danach Planung beziehungsweise Transkription. Die UI zeigt die Schritte als Status und übergibt Steueraktionen an die Sitzungen.

Die Tageswartung aktualisiert nach dem Schnellstart pro UTC-Tag einen Bereich: Bibliotheksbestand → Audiobestand → Audiodauern → Medienzuordnungen → GPS → Ortsauflösung → Transkriptionskandidaten → Bibliotheksbestand. Sie wartet auf die laufende Transkriptionsdatei und pausiert bei interaktiver Medienarbeit. Vor dem Start speichert sie den Schritt als laufend in `runtime.yaml`. Bei Unterbrechung wird der Schritt fortgesetzt. Abschluss oder Fehler schalten am nächsten UTC-Tag weiter. Der Bibliotheksbestand wird erst nach fehlerfreiem Scan veröffentlicht und bei Änderungen gebündelt in die Galerie übernommen.

Die Zeile „Medienzuordnungen“ zählt geprüfte und gesamte Medien. Tags, Kommentarverweise und Datumskorrekturen werden in SQLite-Batches aus den Medien-YAMLs vorbereitet. Nach einer Unterbrechung werden bestätigte Batches wiederverwendet und geänderte Quellen neu gelesen. Erst der vollständige Abgleich ersetzt die aktiven Projektionen.

Manuelle Wiederholungen liegen in einer sitzungsgebundenen In-Memory-Queue und ändern den Rotationsfortschritt nicht. Ein fehlgeschlagener Transkriptionsauftrag bleibt im Journal fehlgeschlagen, bis der Retry ein Ergebnis zurückliefert. Das UI-Ergebnislog zeigt Status, Informationen, Fehler und Transkriptsegmente für die Bibliothekssitzung; ein Bibliothekswechsel verwirft den Verlauf. Es ist getrennt vom auf 50 MiB begrenzten Diagnosepuffer `yaml/diagnostics.log`.

Für Laufzeitdiagnosen schreibt die Präsentationsschicht Zustandswechsel, Fortschrittsmarken und einmalige Hinweise auf lange Phasen asynchron in die einzelne Datei `yaml/diagnostics.log` der aktiven Bibliothek. Sie ist auf 50 MiB begrenzt; bei Erreichen des Limits entfernt die Kompaktierung die ältesten vollständigen Zeilen bis auf rund 45 MiB. So ist Platz für neue Einträge, ohne bei jedem Schreiben die ganze Datei zu kopieren. Ein unabhängiger Watchdog meldet, wenn der UI-Thread zwei Sekunden lang keinen Fortschritt meldet, und nennt den zuletzt markierten Bereich (etwa Polling, Facetten-/Audio-Projektion, Wartungs-/Transkriptionsplanung, Raster oder Betrachter); nach Rückkehr wird die Erholung protokolliert. Langsame UI-Projektionsneubauten erhalten Laufzeitmarken. Die Infrastruktur protokolliert außerdem ausgewählte Audio- und SQLite-Phasen einschließlich Wartezeiten, Zeitlimits und Wiederholungen bei SQLite-Sperren. Das Log dient der Fehleranalyse großer Bibliotheken und ist in [Medienverarbeitung](../instructions/PROCESSING.md) näher beschrieben.

Ein bibliotheksbezogener Root und eine Sitzungs-/Generationszuordnung schützen davor, dass veraltete Workerresultate in eine neu geöffnete Bibliothek gelangen. Abbruch ist kooperativ; ein Worker muss beendet sein, bevor ein konkurrierender Wartungsschritt gemeinsame Ressourcen beansprucht.

Quellbereiche: `crates/application/src/processing/rotation.rs`, `processing.rs`, `audio_library.rs`, `geo_sweep.rs`, `transcription/queue.rs`, `work_priority.rs`; UI: `src/presentation/processing_ui.rs`, `src/transcription_ui.rs`.

## Orte

Orte haben zwei Datenebenen:

1. Foto-Koordinaten stammen aus dem Original beziehungsweise einem EXIF-Adapter.
2. Ein lokaler Ortskatalog wird aus vorbereiteten GeoNames-Daten erzeugt und dient dazu, nahe Orte zu finden.

Beim GPS-Lauf und in der Tageswartung prüft die Anwendung bis zu 10.000 Fotos pro Charge und speichert GPS- und Ortsergebnisse gesammelt in SQLite. Nach Pause geht es an der letzten bestätigten Charge weiter. Beim Neustart werden Dateistempel geprüft und vorhandene Ergebnisse wiederverwendet. Eine fehlende GPS-Angabe oder erfolglose Ortssuche wird ebenfalls gespeichert. Ortsfilter und Ortsbaum unterstützen die Bibliotheksnavigation. Ein Fehler einer Datenquelle ist als Warnung oder Fehler sichtbar; er darf nicht als erfolgreicher leerer Ortsbestand ausgegeben werden.

Quellbereiche: `crates/application/src/geodata.rs`, `media_geo.rs`, `geo_sweep.rs`, `photo_location.rs`, `place_filter/`; Adapter/UI: `src/geodata_db.rs`, `src/geodata_fs.rs`, `src/photo_coordinates_fs.rs`, `src/media_geo_fs.rs`, `src/geo_labels.rs`, `src/geodata_ui.rs`, `src/presentation/place_tree.rs`.

## Transkription

Modellwahl und Modellvorbereitung sind globale Ressourcen. Der Queueablauf inventarisiert Kandidaten, bestimmt bei Fotokommentaren das zugehörige Foto als maßgeblichen Metadatensatz, plant Aufträge und startet lokale Inferenz, sobald Datenbestand und Prioritätsregeln es zulassen. Laden des gespeicherten Journals, Kandidatenprüfung und Veröffentlichung laufen im Worker und werden als getrennte Phasen mit Fortschritt angezeigt. Das Entfernen veralteter Journaleinträge nutzt einen vorbereiteten Membership-Index statt jeden Auftrag gegen den gesamten Kandidatenbestand zu vergleichen. Quelle, Version, Status und Ergebnis werden validiert; Transkripte werden im Einzelmedien-YAML gehalten und durch SQLite für Suche und Arbeitsfortschritt projiziert.

Modelltransport, Dateisystem und native Whisper-Engine sind Adapter. Ein fehlendes oder inkompatibles Modell blockiert die Verarbeitung sichtbar, statt still nichts zu tun. Fehler, Abbruch und Retry gehören zur Queue-/Sitzungslogik. Jeder Auftragseintrag im UI-Ergebnislog zeigt Kategorie und Laufstatus; Transkripttext ist ein eigener filterbarer Logeintrag.

Quellbereiche: `crates/application/src/transcription.rs` und `transcription/`; `crates/domain/src/transcript.rs`; Adapter: `src/transcription_native.rs`, `src/transcription_fs.rs`, `src/transcription_queue_fs.rs`, `src/transcript_codec.rs`, `src/whisper_models_native.rs`.

## Weiterführende Regeln

- Worker, Abbruch, Shutdown und Wartungspriorität: [Medienverarbeitung](../instructions/PROCESSING.md)
- SQLite und Neuaufbau: [Persistenz](../instructions/PERSISTENCE.md)
- Modell-/Geodaten-Downloads: dortige Anleitungen und die genannten Application-Module
