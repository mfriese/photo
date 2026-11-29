# PhotoSuite – Architekturdokumentation

**Stand:** 29. November 2026

**Zweck:** Die Anwendung, ihre fachlichen Bereiche und die wichtigsten Abläufe verständlich machen. Die Dokumente beschreiben den derzeit im Quellcode erkennbaren Aufbau auf konzeptioneller Ebene; konkrete Implementierungsdetails und verbindliche Datenverträge stehen in den jeweils verlinkten Detailanleitungen.

## Dokumente

1. [Systemaufbau und Verantwortlichkeiten](architecture/system.md) – Schichten, Abhängigkeiten, Composition Root, Datenablage und technische Grenzen.
2. [Bibliothek und Medien](architecture/library-and-media.md) – Sammlung, Medienmodell, Galerie, Filter, Datum und Navigation.
3. [Import, Bearbeitung und Organisation](architecture/import-and-organization.md) – Import, Tags, Duplikate, Datumsänderung und Entfernen.
4. [Audio-Diary und Fotokommentare](architecture/audio-diary-and-comments.md) – Aufnahmen, Zuordnungen, Zeitachsen und Wiedergabe.
5. [Hintergrundverarbeitung und Orte](architecture/background-processing-and-places.md) – vorbereitende Indexpflege, Geo-Verarbeitung, Transkription und Workerkoordination.
6. [Zentrale Abläufe](architecture/workflows.md) – Start, Bibliothekswechsel, Import, Kommentaraufnahme und Wartung als nachvollziehbare Schritte.

## So liest du die Dokumente

Beginne mit dem Systemaufbau. Die Domänendokumente erklären danach, welche fachlichen Aufgaben zusammengehören und welche Anwendungsteile daran beteiligt sind. Die Abläufe zeigen, wie mehrere Domänen bei einer Nutzeraktion zusammenarbeiten. Quellpfade dienen als Wegweiser zum aktuellen Verhalten, nicht als vollständiges Symbolverzeichnis.

Für konkrete Änderungsregeln sind ergänzend die passenden Anleitungen maßgeblich:

- Datenhaltung und Rekonstruktion: [Datenverträge](DATA_FORMATS.md), [Persistenz](instructions/PERSISTENCE.md)
- Import, Papierkorb, Datum und Verschieben: [Dateioperationen](instructions/MEDIA_OPERATIONS.md)
- Queue, Audio, Aufnahme, Whisper, Geo und Worker: [Medienverarbeitung](instructions/PROCESSING.md)
- Raster, Baum, Dialoge und native Controls: [Oberfläche](instructions/UI.md)
- App-Bundle und Distribution: [Paketierung](instructions/PACKAGING.md)
- Bedienung: [Benutzerhandbuch](USER_GUIDE.md)

## Pflege

Diese Übersicht ist zusammen mit der Anwendung zu ändern. Bei Codeänderungen müssen die betroffenen Domänen- und Ablaufdokumente geprüft und bei veraltetem Inhalt angepasst werden. [AGENTS.md](../AGENTS.md) macht diese Prüfung zur Arbeitsregel. Wo eine Beschreibung nicht mit dem Code übereinstimmt, gilt der aktuelle Code; die Dokumentation ist anschließend zu korrigieren.

## Umfang und Grenzen

Die Dokumentation ordnet Verantwortlichkeiten und Datenflüsse, ohne jede Rust-Funktion oder jedes UI-Element zu katalogisieren. Sie ersetzt keine Tests, Detailanleitungen, Datenformatverträge oder ein Architekturreview. Der jeweils genannte Stand ist der Stand dieser Dokumentation, kein automatischer Nachweis, dass seitdem keine Implementierungsänderung erfolgt ist.
