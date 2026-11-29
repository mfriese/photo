# Zentrale Abläufe

Die folgenden Abläufe beschreiben den fachlichen Weg durch die Anwendung. Sie nennen bewusst die Verantwortung je Schritt statt jeden Methodenaufruf. Die konkreten Einstiegspunkte und Adapter sind im Code verlinkt.

## Bibliothek öffnen und wechseln

1. Die Präsentation nimmt einen Bibliothekspfad entgegen und reicht ihn an `LibraryOpening` weiter.
2. Application prüft, ob eine Aufnahme ungespeichert ist. Falls ja, wird der Wechsel abgelehnt, damit der Nutzer erst speichert oder verwirft.
3. Beim Wechsel werden bibliotheksgebundene Verarbeitungssitzungen abgebrochen/zurückgesetzt und Wiedergabe beendet.
4. Tag- und Kommentarstände werden aus ihren Cache-/Quellen geladen; Audio-, Datums-, Einstellungs- und Ortsdienste werden auf den neuen Root ausgerichtet.
5. Der Sammlungsworker scannt Partitionen schrittweise. Die UI erhält Medienbatches und kann einen sichtbaren Jahresbereich priorisieren.
6. Verarbeitungsdienste gleichen abgeleitete Indizes anschließend mit dem geöffneten Bestand ab.

Kernstellen: `crates/application/src/library_opening.rs`, `collection.rs`, `src/presentation.rs`.

## Galerie filtern und navigieren

1. Die Präsentation hält Suchtext, Zeitraum/Gruppe, Tag-, Orts- und Medientypauswahl.
2. Application-/Domainfunktionen bestimmen passende Medien und Reihenfolge; fachliche Tag- und Zeitregeln bleiben dabei außerhalb des Rendercodes.
3. Die UI zeigt virtuelle Rasterkacheln. Sichtbare Fotos und Vorschauen werden bedarfsgesteuert von Decodern geladen.
4. Auswahl öffnet Viewer oder startet einen Kontextablauf, etwa Wiedergabe, Kommentaraufnahme oder Ortsansicht.
5. Die Ergebnisse eines Kontextablaufs werden auf die aktuelle Bibliothek und Auswahl zurückgeführt; veraltete Pfade werden abgelehnt.

Kernstellen: `crates/application/src/application.rs`, `collection.rs`, `photo_context.rs`, `place_filter.rs`, `src/presentation/`.

## Import

1. Nutzer wählt Quelle, Ziel und optionale Ablage-/Tagoptionen.
2. Die Application erstellt einen Prüflauf und meldet pro Datei erwartete Zeit, Ziel und mögliche Kollision.
3. Vor dem Kopieren werden Quelle/Ziel validiert. Kopien werden einzeln übertragen und verifiziert; vorhandene identische Dateien können übersprungen werden.
4. Dateiweise Entscheidungen und Fehler bleiben im Ergebnis erhalten. Ein Abbruch stoppt weitere Arbeit und meldet bestätigte Teilerfolge.
5. Tags und abgeleitete Indizes werden aktualisiert. Ein Fehler des Indexes löscht weder Quelle noch bereits erfolgreich kopierte Dateien.

Kernstellen: `crates/application/src/import.rs`, `import_session.rs`, `src/import_fs.rs`, `src/import_ui.rs`. Details: [Dateioperationen](../instructions/MEDIA_OPERATIONS.md).

## Fotokommentar aufnehmen und speichern

1. Nutzer öffnet die Kommentaraufnahme für ein Foto; Application bindet die Sitzung an Bibliotheksroot und Fotoidentität.
2. Ein nativer Aufnahmeadapter liefert Geräte, Pegel, Aufnahmezustand und temporäre Audiodatei.
3. Bei Speichern werden Kommentar-ID, Foto, Aufnahmezeit und Zielpfade validiert.
4. Die Audiodatei wird exklusiv und verifiziert im Kommentare-Ordner veröffentlicht. Vorhandene Zieldateien werden nicht überschrieben.
5. Der maßgebliche Fotodatensatz wird revisionsgeschützt aktualisiert; Kommentarindex und Audioprojektion werden neu geladen oder abgeglichen.
6. Die Galerie und Audiowiedergabe übernehmen die neue Beziehung. Ohne Speichern wird die Aufnahme ausdrücklich verworfen.

Kernstellen: `crates/application/src/comments.rs`, `comments/publication.rs`, `crates/domain/src/comments.rs`, `src/comments_fs.rs`, `src/comment_recorder.rs`.

## Hintergrundwartung und Transkription

1. Nach Öffnen einer Bibliothek werden Audioinventar und Dauern abgeglichen; Kommentar- und Metadatenstände werden geladen.
2. Eine vollständige Medieninventur stellt sicher, dass keine Kandidaten durch einen unvollständigen Scan verloren gehen.
3. Wenn Priorität und Bereitschaft es zulassen, werden GPS-Koordinaten verarbeitet und mit lokal vorbereiteten Ortsdaten abgeglichen.
4. Nach Ende der vorgelagerten Arbeit wird die Queue geplant. Modell und Sprache werden geprüft; Audiokandidaten werden in einem Worker transkribiert.
5. Ergebnis, Fehler oder Abbruch werden in Sessionzustand und Projektionen gemeldet. Maßgebliche Transkript-/Fehlerinformationen verbleiben in den Einzelmedienquellen.
6. Bibliothekswechsel, Pause, Stop oder Fehler steuern die Sitzungen; alte Workerresultate dürfen die neue Sitzung nicht verändern.

Kernstellen: `crates/application/src/processing.rs`, `geo_sweep.rs`, `transcription/queue.rs`, `src/presentation/processing_ui.rs`. Details: [Medienverarbeitung](../instructions/PROCESSING.md).

## Datum korrigieren und optional verschieben

1. Nutzer wählt ein Medium und setzt ein neues Datum oder entfernt eine bisherige Korrektur.
2. Application aktualisiert den logischen Referenzzeitpunkt und die betroffenen Ansichten/Zuordnungen.
3. Nur wenn die physische Verschiebeoption aktiviert ist, prüft ein separater Dateiablauf Ziel, Kollision und aktuelle Quellenidentität.
4. Erfolgreiche Teilschritte bleiben nachvollziehbar; Konflikte blockieren das Verschieben und erzeugen keinen stillen Alternativnamen.

Kernstellen: `crates/application/src/date_correction.rs`, `media_dates.rs`, `src/date_correction_fs.rs`. Details: [Dateioperationen](../instructions/MEDIA_OPERATIONS.md).
