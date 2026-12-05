# Audio-Diary und Fotokommentare

## Fachlicher Zweck

PhotoSuite kennt zwei Audioarten mit unterschiedlichen Bedeutungen:

- **Diary-Aufnahmen** liegen chronologisch in einem Audiojahr und bilden zusammen eine zeitliche Abhörspur.
- **Fotokommentare** sind einzelne Aufnahmen, die einem Foto zugeordnet werden. Ihre Audiodatei bleibt im Jahr der tatsächlichen Aufnahme; die Wiedergabe kann sie beim Datum des referenzierten Fotos einordnen.

Beide Arten werden in einem gemeinsamen Audiobereich abspielbar, ihre Referenz- und Speicherzeiten bleiben aber unterscheidbar.

## Fotokommentarablauf

Die Präsentation wählt ein Foto und öffnet eine Aufnahmesitzung. Application fragt Aufnahmegeräte ab, startet/pausiert/beendet die Aufnahme und hält den Sitzungszustand. Ein Plattformadapter greift auf Mikrofon und Audiodatei zu. **Speichern übernimmt die Finalisierung**: Application fordert den Recorder zum Stoppen auf, wartet mit begrenzter Frist auf seinen Endstatus und startet danach den Hintergrundspeicherworker. Die Abfrage zeigt getrennte Fortschrittsphasen für Finalisierung, Audiozusammenführung, Prüfung, Kopie und Zuordnung. Bei ausbleibendem Recorderstatus bleibt der temporäre Stand erhalten und Speichern oder Verwerfen ist wieder möglich. Nach erfolgreichem Speichern oder bewusstem Verwerfen wird auch der angeforderte Bildwechsel fortgesetzt. Beim Speichern validiert die Domain die Beziehung zwischen Kommentar-ID, Audiodatei und Foto. Application veröffentlicht die Datei kollisionssicher und aktualisiert den maßgeblichen Fotodatensatz; die Kommentarübersicht wird als abgeleitete Projektion gepflegt.

Kommentare können beim Foto wiedergegeben, neu aufgenommen oder entfernt werden. Bibliothekswechsel ist blockiert, solange eine Aufnahme ungespeichert ist oder gerade gespeichert wird.

Quellbereiche: `crates/domain/src/comments.rs`, `crates/application/src/comments.rs` und Untermodule `index`, `publication`, `reconciliation`; Adapter: `src/comment_recorder.rs`, `src/comments_fs.rs`.

## Diary und Wiedergabe

Die Application bereitet pro Jahr eine `DiaryTimeline` aus bestätigten Audioaufnahmen vor. Audiodauer bestimmt Segmentlänge, Zeit bestimmt Reihenfolge. Audiodateien werden durch einen Audioadapter geprüft; die native Wiedergabe wird über einen Playerport gesteuert. Die Präsentation synchronisiert Wiedergabe mit Galerieauswahl und stellt passende Fotos beziehungsweise Fotokommentare dar.

Der kompakte Audioplayer über der Galerie hält eine Foto-/Kommentarprojektion für den aktuellen Filterbereich. Bei Änderung wird diese einmal aus den sichtbaren Medien aufgebaut; beim Auflösen gespeicherter Fotopfade wird ein temporärer Pfadindex über die Medien erstellt. So bleibt der Aufwand linear zur Bibliotheksgröße und vervielfacht sich nicht durch eine erneute Vollsuche pro Foto. Der eigentliche Audioabgleich und die Wiedergabe bleiben in ihren Sitzungen und Adaptern.

Der Button **Transkripte** übernimmt beim Klick die sichtbaren Aufnahmen aus dem nativen Player. Bei deaktiviertem Player-Button öffnet die Galerie dasselbe Fenster über die bereits gefilterte Audio-Projektion, ohne eine Wiedergabesitzung zu starten. Ein Desktop-Worker liest die zugehörigen Medien-YAMLs und erzeugt einen zusammenhängenden Text mit einem Marker pro Kalendertag. Diary-Aufnahmen verwenden ihr Aufnahmedatum, Fotokommentare das wirksame Bilddatum. Die Anzeige ist schreibgeschützt und kopierbar. Der native Speicherdialog exportiert den angezeigten Text als UTF-8-Datei mit der Endung `.txt`. Texte ohne auflösbares Datum bleiben unter „Datum unbekannt“ sichtbar.

Eine Datei im Audioordner ist nicht allein durch Dateiendung sicher ein gültiger Audiostream. Probes und Decodierung gehören in den Audioadapter. Der UI-Thread zeigt Sitzungszustand und Fortschritt an.

Quellbereiche: `crates/domain/src/diary.rs`, `diary_timeline.rs`, `audio_date.rs`; `crates/application/src/diary.rs`, `diary_preparation.rs`, `audio_library.rs`; Desktop: `src/audio.rs`, `src/audio_player.rs`, `src/audio_library_fs.rs`, `src/presentation/diary.rs`, `src/presentation/audio_header.rs`.

## Verknüpfte Daten und Zeitbezug

Eine Fotokommentarzuordnung hat eine Audioidentität und eine Fotoidentität. Die Aufnahmedatei bewahrt tatsächlichen Aufnahmezeitpunkt und Dateipfad. Die Fotoreferenz bestimmt den visuellen Kontext und den Standard-Wiedergabezeitpunkt. Eine optionale Zeitkorrektur kann diesen logischen Bezug überschreiben. Die maßgebliche Zuordnung wird beim Foto verwaltet; SQLite-Katalog und Audioliste sind rekonstruierbare Arbeitsansichten.

Änderungen an Fotoidentität, Pfad oder Aufnahmedatum berühren daher mehr als eine Ansicht. Der zuständige Anwendungsablauf muss betroffene Projektionen aktualisieren und bestätigte Teilerfolge erhalten.

## Verwandte Abläufe und Regeln

- [Fotokommentar aufnehmen und speichern](workflows.md#fotokommentar-aufnehmen-und-speichern)
- [Hintergrundwartung und Transkription](workflows.md#hintergrundwartung-und-transkription)
- [Medienverarbeitung](../instructions/PROCESSING.md)
- [Persistenz](../instructions/PERSISTENCE.md)
