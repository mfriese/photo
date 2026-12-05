# PhotoSuite Companion – App-Importvertrag (API v1)

Status: Schnittstellenvertrag v1 für die Desktop-Implementierung und die separat
anzupassende Android-App. Der Vertrag ist unabhängig von den internen Android-
und Desktop-Schemaversionen. Der End-to-End-Gerätetest steht noch aus.

## Geltungsbereich

Einseitiger, manuell ausgelöster Import in die aktuell geöffnete Desktopbibliothek.
Keine Synchronisation, keine Cloud, keine Löschung am Smartphone. Eine bestätigte
Aufnahme ist eine unveränderliche Übertragungseinheit. Eine neue Aufnahme erhält
bereits beim Aufnahmestart eine zufällige UUID; Wiederholen, Neustart, Export und
erneute Kopplung verändern diese UUID niemals. Eine UUID gilt bibliotheksweit,
unabhängig von Gerät und Aufnahmeart. Nur bestätigte, vollständig gespeicherte
Aufnahmen übertragen. Android muss vor jeder Transfersitzung die ausgewählten
UUIDs gegen die aktuell geöffnete Bibliothek prüfen, auch wenn ein lokaler
Übertragungsmarker existiert. Eine andere Zielbibliothek darf dieselbe Aufnahme
importieren; der Marker am Smartphone ist lediglich Anzeigehilfe.

## Kopplung

Beide Geräte im selben WLAN. Desktop öffnet mit „App Import…“ einen temporären,
an die aktive WLAN-IPv4 und Schnittstelle gebundenen Listener auf einem freien Port.
Der QR-Code soll UTF-8-JSON mit exakt diesen Eigenschaften enthalten:

```json
{
  "protocol": "photosuite-app-import",
  "version": 1,
  "base_url": "https://192.168.178.42:8742",
  "certificate_sha256": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
  "session_token": "EXAMPLE_NOT_A_REAL_TOKEN"
}
```

Die Werte sind illustrative Platzhalter; im tatsächlichen QR-Code ist der Token 43 Base64url-Zeichen lang. Ein neues kryptografisch zufälliges
32-Byte-Token (Base64url ohne Padding) und ein neues TLS-Zertifikat werden für jede
Sitzung erzeugt. Der Fingerabdruck identifiziert die DER-kodierten Zertifikatsbytes,
nicht PEM oder nur den öffentlichen Schlüssel. Android vertraut ausschließlich
diesem Zertifikat für die gescannte IP/Port-Kombination; keine globale Änderung des
TrustStores, keine deaktivierte Zertifikatsprüfung. Keine Redirects. Die IP muss
Teil des Zertifikats sein. Sitzungsschlüssel nur im RAM halten. Keine Tokens,
Zertifikatsdaten, Fotos, Audio, Namen oder Dateipfade in Logs. Beim Schließen,
Bibliothekswechsel, WLAN-Wechsel oder Programmende Verbindung und Schlüssel
verwerfen. Auf beiden Geräten explizite Fehleranzeige, erneutes Scannen bei Ablauf.

Der frühere unverschlüsselte HTTP-Ping entfällt im produktiven Listener.
Der Ping ist jetzt Teil der authentifizierten HTTPS-Sitzung.

## REST-Vertrag

Alle folgenden Endpunkte ausschließlich über die gekoppelte TLS-Verbindung,
mit `Authorization: Bearer <session_token>`. JSON in UTF-8, Content-Type
`application/json`, Antwort `Cache-Control: no-store`.
Keine Endpunkte zum Herunterladen des Bibliotheksbestands. connect dient dem Versionsabgleich; die Authentisierung erfolgt bei jeder Anfrage über den Token, ohne Cookies oder zusätzliche Session-ID.

| Methode | Pfad | Anfrage | Erfolg |
| --- | --- | --- | --- | --- |
| GET | /api/v1/ping | kein Body | 200, Text pong |
| POST | /api/v1/session/connect | JSON: version (1) | 200, JSON: version (1) |
| POST | /api/v1/import/check | JSON: recordings (Liste von Identitäten, siehe unten) | 200, JSON: results |
| POST | /api/v1/import/recordings | multipart/form-data (genau eine Aufnahme) | 201 bei neuem Import, 200 bei identischer Wiederholung |
| GET | /api/v1/import/status | kein Body | 200, JSON: imported, already_imported, failed (nichtnegative Ganze) |

Maximal 500 Identitäten je Check, maximal ein aktiver Upload je Sitzung.
Maximal 64 KiB Metadaten, 512 MiB Audio und 128 MiB Bild je Aufnahme.
Die Grenzen gelten auch bei unbekannter Content-Length während des Streamings.
Keine unbeschränkten RAM- oder Plattenpuffer. Upload ausschließlich in eigene
temporäre Dateien schreiben; Abbruch löscht nur eigene temporäre Dateien.
Server validiert Dateityp und Inhalt vor Veröffentlichung.

### Identität und Metadaten

Beispiel Fotokommentar:

```json
{
  "id": "abcdefab-0000-4000-8000-000000000001",
  "kind": "photo",
  "recorded_at": "2026-12-05T10:30:00+01:00",
  "duration_ms": 24650,
  "title": "",
  "audio_sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "photo": {
    "filename": "IMG_20240312_143200.jpg",
    "taken_at": "2024-03-12T14:32:00+13:00",
    "exif_taken_at": "2024:03:12 14:32:00",
    "similarity_hash": "0123456789abcdef",
    "sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
  }
}
```

Beispiel Tagebuchaufnahme:

```json
{
  "id": "abcdefab-0000-4000-8000-000000000003",
  "kind": "diary",
  "recorded_at": "2026-12-05T11:15:00+01:00",
  "duration_ms": 180000,
  "title": "",
  "audio_sha256": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
  "photo": null
}
```

Prüfsummen sind Beispielwerte. Pflicht: UUID (kanonisch 8-4-4-4-12, nicht nil),
Art (`diary` oder `photo`), RFC3339-Zeit mit numerischem UTC-Offset oder Z,
positive ganzzahlige Millisekunden, Titel (ggf. leer, maximal 8192 UTF-8-Bytes), SHA-256 des vollständigen
unveränderten Audioinhalts als 64 Hex-Zeichen. Bei Diary muss photo null sein.
Bei Photo ist das Fotoobjekt Pflicht, ebenso filename, taken_at und sha256;
exif_taken_at und similarity_hash sind optional/null. Der dHash ist 64 Bit,
16 Hex-Zeichen, orientiertes Foto, 9×8 Luminanzpixel, horizontaler Vergleich
links > rechts, zeilenweise Bits MSB zuerst (entspricht Android-Domain).
Dateiname (maximal 512 UTF-8-Bytes, keine Pfadtrenner) dient nur zur Endungserkennung, niemals als Zielpfad. Foto-URI und
MediaStore-ID bleiben auf dem Smartphone.

Zeitpunkt bedeutet Aufnahmestart, keine Importzeit. Android muss den am
Aufnahmetag gültigen Offset aus der Aufnahmeinformation verwenden; wenn bei
älteren Prototypdaten nur Epoch-Millisekunden und lokaler Dateiname vorliegen,
Offset daraus rekonstruieren, andernfalls die fehlende Information melden,
nicht blind die aktuelle Desktop-Zeitzone verwenden. Der lokale zivile
Zeitanteil bestimmt Jahr und Dateiname; der vollständige Offset bleibt im
Importbeleg nachvollziehbar. EXIF DateTimeOriginal ist eine zivile Zeit,
nicht automatisch UTC. EXIF hat Vorrang bei der Fotoablage. Titel und Dauer
sind Metadaten; Dauer wird am Desktop anhand der Datei ermittelt. Der bisherige
Desktop hat kein Titelfeld – nicht als Tag oder Transkript umdeuten.

Der Check erhält pro Eintrag die flache Identität:
```json
{"recordings":[{"id":"abcdefab-0000-4000-8000-000000000001","recorded_at":"2026-12-05T10:30:00+01:00","audio_sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","photo_sha256":null}]}
```
Bei Fotokommentar ist photo_sha256 die Prüfsumme des mitzusendenden Fotos.
UUID und Hashes werden kleingeschrieben, Zeit wird als RFC3339 kanonisiert;
Audio- und optionaler Fotohash, Aufnahmezeit und durch Foto-Präsenz bestimmte
Art bilden den unveränderlichen Fingerabdruck. Der Check vertraut diesen
Angaben nur für die Planung, nicht als Nachweis über empfangene Dateien.

### Multipart

Felder in Reihenfolge: `metadata` (JSON gemäß Beispiel), `audio`
(Content-Type audio/mp4, M4A/AAC), bei Photo zusätzlich `photo` (Originaldatei
mit geeignetem image/*-Typ). HEIC ist im aktuellen Desktop-Bilddecoder nicht
unterstützt und wird abgelehnt, nicht still konvertiert. Keine Base64-Dateien. Keine zusätzlichen oder
doppelten Felder; Photo darf weder fehlen noch bei Diary mitgesendet werden.
Android berechnet Hashes vor dem Check; beim Upload müssen dieselben Bytes
gelesen werden. Server berechnet SHA-256 über tatsächlich empfangene Bytes
und vergleicht sie. Keine Neukompression. Client behält Quelle bis zur
Bestätigung und auch danach.

### Antworten

Ein Check-Ergebnis oder einzelnes Uploadergebnis hat die Form:
```json
{"id":"abcdefab-0000-4000-8000-000000000001","status":"already_imported"}
```
Check umschließt die Einträge mit `{"results":[...]}`.
Status: `new` (nicht vorhanden), `resume` (reserviert, nicht vollständig),
`already_imported` (dauerhaft bestätigt), `conflict` (gleiche UUID, andere
Identität); Upload zusätzlich `imported`. Check liefert alle Resultate in
Anfragereihenfolge; nur new/resume hochladen. Die HTTP-Antwort darf erst nach
dem bestätigten fachlichen Abschluss imported lauten. Ein Clientabbruch
nach erfolgreichem Servercommit wird beim nächsten Check erkannt. Die
Statuszähler des Servers zählen tatsächliche Uploadresultate; der Client
zählt schon im Check erkannte Dubletten separat.

Fehlerantwort: `{"code":"uuid_conflict","message":"..."}`. Codes und HTTP:
400 invalid_request, 401 unauthorized, 408 timeout (30 Sekunden ohne weitere Multipart-Daten), 409 uuid_conflict oder busy,
413 too_large, 415 unsupported_media (erlaubte Bilddateiendungen: jpg/jpeg/png/webp/tif/tiff/gif/bmp), 422 invalid_media bzw. checksum_mismatch,
500 internal_error (auch nicht genauer klassifizierbare Ziel-/Indexfehler), 507 insufficient_storage (temporäre Datei kann nicht angelegt oder geschrieben werden). Texte sind für Benutzer,
Codes für die Clientlogik. Netzwerkfehler, 408, 500/507/busy: später erneut prüfen
und wiederholen; 401 neu koppeln; 409 uuid_conflict nicht automatisch mit
neuer UUID umgehen. Kein stilles Erfolgssignal. Client kann nach jeder
Einzelaufnahme Fortschritt aktualisieren, die übrigen bei Fehler fortsetzen,
soweit die Verbindung intakt ist.

## Dauerhafte Wiederholungssicherheit

Je Bibliothek und UUID ein kleines versioniertes YAML unter
`yaml/app-import/<uuid>.yaml`. Dieses Journal ist die maßgebliche
Transferidentität (keine zweite Kommentar- oder Audiokatalogprojektion).
Kein alleiniger SQLite-Marker. Ein Beleg enthält Version 1, UUID, RFC3339-Zeit,
Audio- und optional Fotohash, die gewählten relativen Audio-/Fotopfade und
completed (false/true). Exakte Struktur in den Formatfixtures.
UUID wird vor jeder Pfadbildung geprüft. Beispiel: [Diary-Beleg](../../tests/fixtures/formats/app-import/v1/diary.yaml),
[Kommentar-Beleg](../../tests/fixtures/formats/app-import/v1/comment.yaml). Der Belegspeicher verwendet
revisionengeprüfte atomare Schreibvorgänge, maximal 64 KiB, keine Symlinks,
unbekannte Versionen/Felder sind Fehler und bleiben erhalten.

1. Daten validieren und Hashes prüfen. Bei bereits abgeschlossenem Beleg
   gleiche Identität überspringen; bei anderer Identität Konflikt.
2. Bei neuer UUID konfliktfreie Zielpfade ermitteln und vor Medienveröffentlichung
   dauerhaft reservieren (completed=false). Keine konkurrierenden Importworker.
3. Bei Retry einer offenen Reservierung dieselben Pfade nutzen; vorhandene
   Audiodateien nur bei Bytegleichheit, Fotodateien nach der unten definierten
   Zuordnungsprüfung wiederverwenden. Sonst Konflikt
   statt Überschreiben oder Suffixwechsel. Fehlende Dateien noch veröffentlichen.
4. Kommentar im Foto-YAML mit derselben UUID und Audioreferenz dauerhaft
   ergänzen. Vorhandene Kommentare erhalten. SQLite ist nur Projektion.
5. Nach vollständiger Veröffentlichung und Zuordnung den Beleg atomar
   auf completed=true setzen. Indexfehler sind sichtbare reparierbare Teilerfolge.
   Ausstehende Projektion beim nächsten Lauf reparieren.
6. Nach expliziter späterer Löschung des importierten Mediums bleibt der Beleg
   als Importhistorie bestehen; erneutes Senden erzeugt nicht ungefragt Ersatz.

Der Beleg ist keine aktuelle Pfadidentität für spätere Dateiverschiebungen;
abgeschlossene Belege dokumentieren die ursprüngliche Veröffentlichung.
Offene Belege müssen vor konkurrierenden Bearbeitungen geschützt werden.
Datei- und Kommentarauswahl erfolgen nicht anhand der Belegpfade anderer
Aufnahmen, sondern anhand des aktuellen Medienbestands.

## Medienpublikation und Matching

Tagebuch: year/audio/diary/aud_YYYYMMDD_HHMMSS[_001].m4a.
Kommentar: year/audio/comments/com_YYYYMMDD_HHMMSS[_001].m4a, Jahr und Zeit
der Audioaufnahme. Foto: year/month/img_YYYYMMDD_HHMMSS[_001].ext.
Die existierende Import- und Kommentarlogik entscheidet die Namenskollisionen
und verwendet ihre exklusive geprüfte Kopie; Quellen werden nicht verändert.

Fotos werden zuerst im Bibliotheksbestand auf Bytegleichheit geprüft. Bei
nicht bytegleichen Fotos werden Kandidaten mit dem Dateinamen-Zeitstempel
im Fenster von ±2 Sekunden zum EXIF-/Fotozeitpunkt untersucht. Identische
ausgerichtete Bildpixel haben Vorrang vor ähnlichen Treffern. Für ähnliche
Treffer gelten gemeinsam:
- JPEG/PNG, unterstützte Einzelbilder, gleicher Farbraum, Farbprofil und
  Farbtiefe; Seitenverhältnis höchstens 1 % Abweichung.
- Auf dem Desktop neu berechnete orientierte 9×8-RGBA-Vorschau (Triangle-Filter).
- 64-Bit-dHash, Luminanzgewichte 299/587/114, Hamming-Distanz höchstens 3.
- Über die 288 RGBA-Komponenten mittlere absolute Abweichung höchstens 3
  von 255 und maximale Einzelabweichung höchstens 18.
- Genau ein ähnlicher Kandidat; bei Mehrdeutigkeit neues Foto importieren.

Der vom Client übermittelte dHash ist eine zusätzliche Information, niemals
ein Zuordnungsbeweis. Die Desktop-Bilddaten entscheiden. Diese Schwellen
sind konservativ und gelten ausschließlich für die Kommentarzuordnung,
niemals zur Duplikatlöschung. Bei anderer Datei ohne sicheren Treffer das
mitgesendete Foto nach den bestehenden Regeln neu importieren. Mehrere
unterschiedliche UUIDs am gleichen Foto bleiben erhalten. Fehlt die Fotoquelle,
kein unverbundenes Kommentar-Audio importieren. Die Aufnahme bleibt auf Android.

Der Kommentar wird beim wirksamen Datum des Fotos im Player einsortiert,
die Audiodatei bleibt beim ursprünglichen Aufnahmestart. Beim Schließen des Importdialogs wird bei Änderungen der bestehende
Bibliotheksaktualisierungspfad verwendet; kein unabhängiger zweiter
Verarbeitungsmechanismus. Während des Dialogs werden neue Wartungsaufträge
über die vorhandene Foreground-Sperre zurückgehalten.

## Architektur und Freigabeprüfungen

Android: QR-Scanner und TLS-Client in Infrastructure, Workflow in Application,
Aufnahmeidentität und Übertragungsresultate in Domain, Status in Presentation.
Desktop: HTTP-Adapter übergibt validierte temporäre Dateien an Application;
UUID/Datum/Konfliktentscheidungen in Domain/Application; Dateisystem und
YAML über Adapter. Kein REST-Zugriff auf DB-Interna. Logs nur zu Sitzungsstart,
Abbruch, aggregiertem Fortschritt, Fehlerklasse und Dauer.

Vor Freigabe: erneuter Upload nach Neustart und SQLite-Verlust, gleiche UUID
mit abweichenden Bytes, zwei Aufnahmen innerhalb einer Sekunde, mehrere
Kommentare zum selben Foto, Abbruch an jeder dauerhaften Publikationsgrenze,
Verbund aus Foto/Audio/YAML, beschädigte Dateien, Symlinks, zu wenig Speicher,
ungültige TLS-Pins/Tokens sowie WLAN-/Bibliothekswechsel testen. Ausschließlich
synthetische temporäre Fixtures. Keine echten Benutzerbibliotheken.
