# Bibliothek und Medien

## Fachlicher Zweck

Eine Bibliothek ist ein Ordnerbaum mit Medien und zugehörigen Verwaltungsdaten. PhotoSuite scannt Medien inkrementell und zeigt sie in einer Galerie, die nach Ordnergruppe, Zeitraum, Textsuche, Medientyp, Tags und gegebenenfalls Orten gefiltert wird. Jahres- und Monatsnavigation folgt der physischen Ordnerstruktur; eine korrigierte Aufnahmezeit kann die logische Gruppierung ändern, ohne den Originalpfad zu ändern.

## Verantwortlichkeiten

- **Domäne:** `Media`, Medientyp, Aufnahme-/Referenzzeit, relative `LibraryFile`-Identität, Zeitwerte und Gruppenzuordnung (`crates/domain/src/lib.rs`, `capture_time.rs`, `tags.rs`).
- **Sammlung laden:** `collection::CollectionSession` zeigt einen letzten bestätigten SQLite-Inventarsnapshot sofort vorläufig an und gleicht ihn im Hintergrund mit dem Dateisystem ab. Cache und Dateisystem liefern höchstens 128 Medien pro UI-Ereignis, damit kein Gesamtbestand in einem Frame verarbeitet wird. Jahresordner und Einträge kommen in absteigender Pfadreihenfolge direkt in die Galerie; es gibt keine globale Sortierung der anwachsenden oder vollständigen Bibliothek. Tag-/Ortsoptionen werden gebündelt aktualisiert. Der Worker meldet Scan- und Snapshot-Schreibfortschritt, priorisiert sichtbare Bereiche und publiziert nur nach vollständig fehlerfreiem Scan einen neuen Inventarsnapshot (`crates/application/src/collection.rs`, `src/library_db.rs`).
- **Öffnen/Wechseln:** `library_opening::LibraryOpening` setzt zustandsbehaftete Sitzungen zurück oder öffnet sie für einen neuen Root (`crates/application/src/library_opening.rs`).
- **Galerie:** `Suite` hält Auswahl, Filter und Ansichtsstatus; Komponenten unter `src/presentation/` rendern Bibliothek, Baum, Tags, Wand und Viewer.
- **Adapter:** Dateisystemrepository, Bilddecoder, EXIF-Leser, Video-Preview und System-Opener liegen im Desktop-Projekt (`src/infrastructure/`, `src/media_records_fs.rs`, `src/image_loader.rs`, `src/video.rs`).

## Medienidentität und Zeit

Ein Medienobjekt trägt einen Pfad, seine Gruppe sowie optional ermittelte oder manuell gesetzte Zeitreferenzen. Die physische Position, tatsächliche Aufnahmezeit und logische Galerie-/Wiedergabezeit sind unterschiedliche Bedeutungen. Fotokommentare besitzen zusätzlich eine echte Aufnahmestartzeit und verweisen auf ein Foto. Ein Zeitkorrekturwert kann die Anzeige und Zuordnung ändern, ohne die ursprünglichen Bytes oder den Pfad zu ändern.

Die Domäne validiert relative Medienreferenzen und verhindert, dass technische Details wie EXIF-Auslesen in fachliche Identitäten eingebaut werden. Die Adapter liefern die Informationen, aus denen die Domain oder Application ein gültiges Modell bildet.

## Anzeige und Filter

Für die Galerie werden Medien nach aktiver Gruppe und Suche ausgewählt; Tag- und Ortsfilter ergänzen diese Eingrenzung. Mehrere Tagauswahlen werden fachlich als Schnittmenge behandelt. Für Orte kann eine Auswahl mehrere Treffer umfassen. Die Audioordner verwenden dieselbe Bibliotheksnavigation, werden in der Galerie aber als eigener Medienbereich behandelt und nicht wie Fotos angezeigt.

Die Darstellung verwaltet Auswahl, Scrollziel, Vorschaugröße, Beschnitt und Viewerzustand. Dateiscans, Vorschaudecodierung und Ortsabfragen gehören nicht in den UI-Thread.

## Verwandte Abläufe

- [Bibliothek öffnen und wechseln](workflows.md#bibliothek-öffnen-und-wechseln)
- [Galerie filtern und navigieren](workflows.md#galerie-filtern-und-navigieren)
- [Datum korrigieren](import-and-organization.md#datum-korrigieren)

## Weiterführende Regeln

- [Oberfläche](../instructions/UI.md)
- [Dateioperationen](../instructions/MEDIA_OPERATIONS.md)
- [Persistenz](../instructions/PERSISTENCE.md)
- [Benutzerhandbuch](../USER_GUIDE.md)
