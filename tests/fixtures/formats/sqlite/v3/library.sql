CREATE TABLE index_state (
 id INTEGER PRIMARY KEY CHECK(id=1), instance TEXT NOT NULL,
 tags_revision INTEGER NOT NULL DEFAULT 0,
 comments_revision INTEGER NOT NULL DEFAULT 0,
 transcription_revision INTEGER NOT NULL DEFAULT 0,
 change_sequence INTEGER NOT NULL DEFAULT 0
) STRICT;
INSERT INTO index_state(id,instance) VALUES(1,lower(hex(randomblob(16))));
CREATE TABLE media (
 path TEXT PRIMARY KEY, kind TEXT NOT NULL CHECK(kind IN ('photo','video','audio')),
 metadata_path TEXT NOT NULL, recorded_at TEXT, reference_at TEXT
) STRICT;
CREATE TABLE collection_inventory (path TEXT PRIMARY KEY) STRICT;
CREATE TABLE collection_inventory_state (
 id INTEGER PRIMARY KEY CHECK(id=1), completed_at TEXT NOT NULL
) STRICT;
CREATE INDEX media_by_reference_time ON media(reference_at,path);
CREATE INDEX media_by_kind_time ON media(kind,reference_at,path);
CREATE TABLE media_tags (
 media_path TEXT NOT NULL REFERENCES media(path), tag_name TEXT NOT NULL CHECK(length(tag_name) BETWEEN 1 AND 100),
 PRIMARY KEY(media_path,tag_name)
) STRICT;
CREATE INDEX media_tags_by_name ON media_tags(tag_name,media_path);
CREATE VIEW tags AS SELECT tag_name AS name, count(*) AS media_count FROM media_tags GROUP BY tag_name;
CREATE TABLE media_geo (
 media_path TEXT PRIMARY KEY REFERENCES media(path),source_bytes INTEGER NOT NULL CHECK(source_bytes>=0),source_modified TEXT NOT NULL,
 status TEXT NOT NULL CHECK(status IN ('missing','invalid','available')),latitude REAL,longitude REAL,error TEXT NOT NULL DEFAULT '',
 place_id INTEGER,place_name TEXT,place_ascii_name TEXT,place_latitude REAL,place_longitude REAL,country_code TEXT,admin1_code TEXT,distance_meters REAL,dataset_sha256 TEXT,
 CHECK((status='available' AND latitude BETWEEN -90 AND 90 AND longitude BETWEEN -180 AND 180 AND latitude IS NOT NULL AND longitude IS NOT NULL) OR (status!='available' AND latitude IS NULL AND longitude IS NULL)),
 CHECK(place_id IS NULL OR (place_id>0 AND status='available' AND place_name IS NOT NULL AND place_ascii_name IS NOT NULL AND place_latitude IS NOT NULL AND place_longitude IS NOT NULL AND country_code IS NOT NULL AND admin1_code IS NOT NULL AND distance_meters IS NOT NULL AND distance_meters>=0 AND dataset_sha256 IS NOT NULL AND length(dataset_sha256)=64))
) STRICT;
CREATE INDEX geo_by_country_region ON media_geo(country_code,admin1_code,media_path) WHERE status='available';
CREATE INDEX geo_by_place ON media_geo(place_id,media_path) WHERE place_id IS NOT NULL;
CREATE INDEX geo_by_coordinates ON media_geo(latitude,longitude) WHERE status='available';
CREATE VIEW geo_overview AS SELECT media_path,status,latitude,longitude,place_name,country_code,admin1_code,distance_meters FROM media_geo;
CREATE TABLE audio_comments (
 id TEXT PRIMARY KEY, photo_path TEXT NOT NULL REFERENCES media(path), audio_path TEXT NOT NULL REFERENCES media(path),
 UNIQUE(audio_path)
) STRICT;
CREATE INDEX comments_by_photo ON audio_comments(photo_path,audio_path);
CREATE TABLE audio_durations (
 media_path TEXT PRIMARY KEY REFERENCES media(path), year TEXT NOT NULL,
 seconds REAL NOT NULL CHECK(seconds>0), source_bytes INTEGER NOT NULL CHECK(source_bytes>=0), source_modified TEXT NOT NULL
) STRICT;
CREATE INDEX durations_by_year ON audio_durations(year,media_path);
CREATE TABLE audio_verifications (year TEXT PRIMARY KEY, last_full_verified TEXT) STRICT;
CREATE TABLE transcription_jobs (
 source_path TEXT PRIMARY KEY REFERENCES media(path), record_path TEXT NOT NULL REFERENCES media(path),
 source_bytes INTEGER NOT NULL CHECK(source_bytes>=0), source_modified TEXT NOT NULL,
 status TEXT NOT NULL CHECK(status IN ('pending','complete','failed')), error TEXT NOT NULL DEFAULT ''
) STRICT;
CREATE INDEX jobs_by_status ON transcription_jobs(status,source_path);
CREATE INDEX jobs_by_record ON transcription_jobs(record_path,source_path);
CREATE VIEW media_overview AS SELECT m.path,m.kind,m.metadata_path,m.recorded_at,m.reference_at,
 (SELECT group_concat(tag_name, ', ') FROM (SELECT tag_name FROM media_tags WHERE media_path=m.path ORDER BY tag_name)) AS tags,
 (SELECT seconds FROM audio_durations WHERE media_path=m.path) AS audio_seconds
 FROM media m;
CREATE VIEW transcription_overview AS SELECT source_path,record_path,status,error,source_bytes,source_modified FROM transcription_jobs;
PRAGMA user_version=3;
PRAGMA application_id=1347634516;
INSERT INTO media VALUES ('2024/01/a.jpg','photo','yaml/2024/01/a.jpg.yaml',NULL,NULL);
INSERT INTO media_tags VALUES ('2024/01/a.jpg','existing');
INSERT INTO collection_inventory VALUES ('2024/01/a.jpg');
INSERT INTO collection_inventory_state VALUES (1,'2026-12-01 00:00:00');
