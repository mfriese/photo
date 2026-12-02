//! Derived per-photo GPS/location rows. No YAML or original media writes.
use crate::{
    domain::{geo::Coordinates, tags::LibraryFile},
    library_db::{self, Database},
};
use photosuite_application::{
    geodata::Place,
    media_geo::{
        Fingerprint, LocationIndex, PlaceUpdate, Position, PositionBatch, Repository,
        ResolvedPlace, Snapshot,
    },
    photo_location::CoordinateSource,
};
use std::{
    fs,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::UNIX_EPOCH,
};
pub struct SqlitePhotoGeo {
    pub database: Arc<Database>,
    pub coordinates: Arc<dyn CoordinateSource>,
}
fn version(root: &Path, photo: &LibraryFile) -> Result<Fingerprint, String> {
    let path = crate::metadata_fs::library_path(root, photo.as_str(), false)?;
    let m = fs::symlink_metadata(path).map_err(|e| format!("Foto ist nicht erreichbar: {e}"))?;
    if !m.is_file() || m.file_type().is_symlink() {
        return Err("Foto ist keine reguläre Datei".into());
    }
    let modified = m.modified().map_err(|e| e.to_string())?;
    let modified = match modified.duration_since(UNIX_EPOCH) {
        Ok(t) => format!("{}.{:09}", t.as_secs(), t.subsec_nanos()),
        Err(e) => format!(
            "-{}.{:09}",
            e.duration().as_secs(),
            e.duration().subsec_nanos()
        ),
    };
    Ok(Fingerprint {
        bytes: m.len(),
        modified,
    })
}
fn cancelled(stop: &AtomicBool) -> Result<(), String> {
    if stop.load(Ordering::Relaxed) {
        Err("GPS-Prüfung abgebrochen".into())
    } else {
        Ok(())
    }
}
impl LocationIndex for SqlitePhotoGeo {
    fn locations(
        &self,
        root: &Path,
        stop: &AtomicBool,
    ) -> Result<Vec<photosuite_application::media_geo::LocatedPhoto>, String> {
        cancelled(stop)?;
        let labels = crate::geo_labels::labels()?;
        self.database.read(root, |tx| {
            let mut statement = tx.prepare("SELECT media_path,country_code,place_id,place_name,admin1_code FROM media_geo WHERE status='available' AND place_id IS NOT NULL AND length(country_code)=2 ORDER BY media_path")?;
            let mut rows = statement.query([])?;
            let mut locations = Vec::new();
            while let Some(row) = rows.next()? {
                if stop.load(Ordering::Relaxed) { return Err(library_db::invalid("Ortsliste abgebrochen")); }
                let country:String=row.get(1)?;
                let region:String=row.get(4)?;
                locations.push(photosuite_application::media_geo::LocatedPhoto {
                    photo: LibraryFile::new(row.get(0)?).map_err(library_db::invalid)?,
                    country_name:labels.country(&country),region:labels.region(&country,&region),
                    country, place_id: row.get(2)?, place_name: row.get(3)?,
                });
            }
            Ok(locations)
        })
    }
}
const POSITION_SQL: &str =
    "SELECT status,latitude,longitude,error,place_id,place_name,place_ascii_name,
            place_latitude,place_longitude,country_code,admin1_code,distance_meters,dataset_sha256
     FROM media_geo WHERE media_path=?1 AND source_bytes=?2 AND source_modified=?3";

fn cached(
    statement: &mut rusqlite::Statement<'_>,
    photo: &LibraryFile,
    fingerprint: &Fingerprint,
) -> rusqlite::Result<Option<Snapshot>> {
    library_db::optional(statement.query_row(
        rusqlite::params![photo.as_str(), fingerprint.bytes, fingerprint.modified],
        |r| {
            let status: String = r.get(0)?;
            let position = match status.as_str() {
                "missing" => Position::Missing,
                "invalid" => Position::Invalid(r.get(3)?),
                "available" => Position::Present(
                    Coordinates::new(r.get(1)?, r.get(2)?).map_err(library_db::invalid)?,
                ),
                _ => return Err(library_db::invalid("Ungültiger GPS-Cachestatus")),
            };
            let place_dataset: Option<String> = r.get(12)?;
            let resolved = if let Some(id) = r.get::<_, Option<i64>>(4)? {
                Some(ResolvedPlace {
                    place: Place {
                        id,
                        name: r.get(5)?,
                        ascii_name: r.get(6)?,
                        latitude: r.get(7)?,
                        longitude: r.get(8)?,
                        country_code: r.get(9)?,
                        admin1_code: r.get(10)?,
                    },
                    distance_meters: r.get(11)?,
                    dataset_sha256: place_dataset
                        .clone()
                        .ok_or_else(|| library_db::invalid("GeoNames-Prüfnachweis fehlt"))?,
                })
            } else {
                None
            };
            Ok(Snapshot {
                fingerprint: fingerprint.clone(),
                position,
                resolved,
                place_dataset,
            })
        },
    ))
}

impl SqlitePhotoGeo {
    fn load_positions(
        &self,
        root: &Path,
        photos: &[LibraryFile],
        cached_only: bool,
        retry_invalid: bool,
        stop: &AtomicBool,
    ) -> Result<PositionBatch, String> {
        let _operation = crate::diagnostics::operation(root, "gps.positions_batch");
        let fingerprints = photos
            .iter()
            .map(|photo| {
                cancelled(stop)?;
                version(root, photo)
            })
            .collect::<Vec<_>>();
        cancelled(stop)?;
        let indexed = self.database.read(root, |tx| {
            let mut query = tx.prepare_cached(POSITION_SQL)?;
            photos
                .iter()
                .zip(&fingerprints)
                .map(|(photo, version)| match version {
                    Ok(version) => cached(&mut query, photo, version),
                    Err(_) => Ok(None),
                })
                .collect::<rusqlite::Result<Vec<_>>>()
        })?;
        let mut changed = Vec::new();
        let mut results = Vec::with_capacity(photos.len());
        for ((photo, fingerprint), indexed) in photos.iter().zip(fingerprints).zip(indexed) {
            cancelled(stop)?;
            let result = fingerprint.and_then(|fingerprint| {
                if cached_only
                    || indexed.as_ref().is_some_and(|snapshot| {
                        !retry_invalid || !matches!(snapshot.position, Position::Invalid(_))
                    })
                {
                    return Ok(indexed);
                }
                let position = match self.coordinates.coordinates(root, photo, stop) {
                    Ok(Some(point)) => Position::Present(point),
                    Ok(None) => Position::Missing,
                    Err(error) => Position::Invalid(error),
                };
                cancelled(stop)?;
                let snapshot = Snapshot {
                    fingerprint,
                    position,
                    resolved: None,
                    place_dataset: None,
                };
                changed.push((photo, results.len()));
                Ok(Some(snapshot))
            });
            results.push(result);
        }
        if !changed.is_empty() {
            self.database.transaction(root, |tx| {
                cancelled(stop).map_err(library_db::invalid)?;
                let mut write = tx.prepare_cached(
                    "INSERT INTO media_geo(media_path,source_bytes,source_modified,status,latitude,longitude,error)
                     VALUES(?1,?2,?3,?4,?5,?6,?7)
                     ON CONFLICT(media_path) DO UPDATE SET
                     source_bytes=excluded.source_bytes,source_modified=excluded.source_modified,
                     status=excluded.status,latitude=excluded.latitude,longitude=excluded.longitude,error=excluded.error,
                     place_id=NULL,place_name=NULL,place_ascii_name=NULL,place_latitude=NULL,place_longitude=NULL,
                     country_code=NULL,admin1_code=NULL,distance_meters=NULL,dataset_sha256=NULL
                     WHERE media_geo.source_bytes!=excluded.source_bytes OR media_geo.source_modified!=excluded.source_modified
                     OR media_geo.status!=excluded.status OR media_geo.error!=excluded.error
                     OR media_geo.latitude IS NOT excluded.latitude OR media_geo.longitude IS NOT excluded.longitude"
                )?;
                for (photo, index) in changed {
                    // The row may have changed between the EXIF read and admission to this transaction.
                    let snapshot = results[index].as_ref().ok().and_then(Option::as_ref)
                        .expect("only successful probes are staged");
                    if version(root, photo).as_ref() != Ok(&snapshot.fingerprint) {
                        results[index] = Err("Foto während der GPS-Prüfung geändert; erneut versuchen".into());
                        continue;
                    }
                    library_db::media(tx, photo)?;
                    let (status, latitude, longitude, error) = match &snapshot.position {
                        Position::Missing => ("missing", None, None, String::new()),
                        Position::Invalid(error) => ("invalid", None, None, error.chars().take(2048).collect()),
                        Position::Present(p) => ("available", Some(p.latitude()), Some(p.longitude()), String::new()),
                    };
                    write.execute(rusqlite::params![photo.as_str(), snapshot.fingerprint.bytes, snapshot.fingerprint.modified, status, latitude, longitude, error])?;
                    cancelled(stop).map_err(library_db::invalid)?;
                }
                tx.execute("UPDATE index_state SET change_sequence=change_sequence+1 WHERE id=1", [])?;
                Ok(())
            })?;
        }
        Ok(results)
    }
}
impl Repository for SqlitePhotoGeo {
    fn inspect(
        &self,
        root: &Path,
        photo: &LibraryFile,
        stop: &AtomicBool,
    ) -> Result<Snapshot, String> {
        self.load_positions(root, std::slice::from_ref(photo), false, true, stop)?
            .pop()
            .expect("one photo")?
            .ok_or_else(|| "GPS-Prüfung ohne Ergebnis".into())
    }

    fn cached_position(
        &self,
        root: &Path,
        photo: &LibraryFile,
        stop: &AtomicBool,
    ) -> Result<Option<Snapshot>, String> {
        self.positions_batch(root, std::slice::from_ref(photo), true, false, stop)?
            .pop()
            .expect("one photo")
    }

    fn positions_batch(
        &self,
        root: &Path,
        photos: &[LibraryFile],
        cached_only: bool,
        retry_invalid: bool,
        stop: &AtomicBool,
    ) -> Result<PositionBatch, String> {
        self.load_positions(root, photos, cached_only, retry_invalid, stop)
    }

    fn save_place(
        &self,
        root: &Path,
        photo: &LibraryFile,
        expected: &Fingerprint,
        resolved: &ResolvedPlace,
        stop: &AtomicBool,
    ) -> Result<(), String> {
        self.save_places_batch(
            root,
            &[PlaceUpdate {
                photo: photo.clone(),
                fingerprint: expected.clone(),
                dataset: resolved.dataset_sha256.clone(),
                resolved: Some(resolved.clone()),
            }],
            stop,
        )
    }

    fn save_places_batch(
        &self,
        root: &Path,
        updates: &[PlaceUpdate],
        stop: &AtomicBool,
    ) -> Result<(), String> {
        if updates.is_empty() {
            return Ok(());
        }
        let _operation = crate::diagnostics::operation(root, "gps.places_batch");
        self.database.transaction(root, |tx| {
            let mut write = tx.prepare_cached(
                "UPDATE media_geo SET place_id=?1,place_name=?2,place_ascii_name=?3,place_latitude=?4,
                 place_longitude=?5,country_code=?6,admin1_code=?7,distance_meters=?8,dataset_sha256=?9
                 WHERE media_path=?10 AND source_bytes=?11 AND source_modified=?12 AND status='available'"
            )?;
            for update in updates {
                cancelled(stop).map_err(library_db::invalid)?;
                if version(root, &update.photo).as_ref() != Ok(&update.fingerprint) {
                    return Err(library_db::invalid("Foto während der Ortssuche geändert; erneut versuchen"));
                }
                if update.dataset.len() != 64 || !update.dataset.bytes().all(|byte| byte.is_ascii_hexdigit())
                    || update.resolved.as_ref().is_some_and(|r| {
                        r.dataset_sha256 != update.dataset || !r.distance_meters.is_finite() || r.distance_meters < 0.
                    }) {
                    return Err(library_db::invalid("Ungültiges Ortsergebnis"));
                }
                let place = update.resolved.as_ref().map(|r| &r.place);
                let changed = write.execute(rusqlite::params![
                    place.map(|p| p.id), place.map(|p| &p.name), place.map(|p| &p.ascii_name),
                    place.map(|p| p.latitude), place.map(|p| p.longitude), place.map(|p| &p.country_code),
                    place.map(|p| &p.admin1_code), update.resolved.as_ref().map(|r| r.distance_meters),
                    update.dataset, update.photo.as_str(), update.fingerprint.bytes, update.fingerprint.modified
                ])?;
                if changed != 1 {
                    return Err(library_db::invalid("GPS-Cache wurde geändert; Ortssuche wiederholen"));
                }
            }
            cancelled(stop).map_err(library_db::invalid)?;
            tx.execute("UPDATE index_state SET change_sequence=change_sequence+1 WHERE id=1", [])?;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    struct Source {
        calls: AtomicUsize,
    }
    impl CoordinateSource for Source {
        fn coordinates(
            &self,
            _: &Path,
            _: &LibraryFile,
            _: &AtomicBool,
        ) -> Result<Option<Coordinates>, String> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            Ok(Some(Coordinates::new(52.52, 13.41).unwrap()))
        }
    }
    #[test]
    fn library_sweep_persists_positive_negative_and_invalid_results_without_sidecars() {
        struct Fixture;
        impl CoordinateSource for Fixture {
            fn coordinates(
                &self,
                _: &Path,
                photo: &LibraryFile,
                _: &AtomicBool,
            ) -> Result<Option<Coordinates>, String> {
                match photo.as_str() {
                    "available.jpg" => Ok(Some(Coordinates::new(0., 0.).unwrap())),
                    "missing.jpg" => Ok(None),
                    _ => Err("Ungültige GPS-Daten".into()),
                }
            }
        }
        let root = tempfile::tempdir().unwrap();
        let photos = ["available.jpg", "missing.jpg", "invalid.jpg"].map(|name| {
            fs::write(root.path().join(name), b"original").unwrap();
            LibraryFile::new(name.into()).unwrap()
        });
        let database = Arc::new(Database);
        let repository = Arc::new(SqlitePhotoGeo {
            database: database.clone(),
            coordinates: Arc::new(Fixture),
        });
        let mut sweep = photosuite_application::geo_sweep::Session::new(repository, Arc::default());
        sweep.sync(root.path(), photos.to_vec());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while !sweep.complete() {
            sweep.poll(true);
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert_eq!(sweep.progress().checked, 3);
        database
            .transaction(root.path(), |tx| {
                for status in ["available", "missing", "invalid"] {
                    let n: i64 = tx.query_row(
                        "SELECT count(*) FROM media_geo WHERE status=?1",
                        [status],
                        |r| r.get(0),
                    )?;
                    assert_eq!(n, 1);
                }
                Ok(())
            })
            .unwrap();
        for photo in photos {
            assert!(!root.path().join(photo.metadata_path().unwrap()).exists());
            assert_eq!(
                fs::read(root.path().join(photo.as_str())).unwrap(),
                b"original"
            );
        }
    }
    #[test]
    fn gps_batch_reuses_confirmed_rows_and_place_batch_rolls_back_on_conflict() {
        let root = tempfile::tempdir().unwrap();
        let root = root.path();
        let photos = ["first.jpg", "second.jpg"].map(|name| {
            fs::write(root.join(name), b"original").unwrap();
            LibraryFile::new(name.into()).unwrap()
        });
        let source = Arc::new(Source {
            calls: AtomicUsize::new(0),
        });
        let db = Arc::new(Database);
        let repo = SqlitePhotoGeo {
            database: db.clone(),
            coordinates: source.clone(),
        };
        let stop = AtomicBool::new(false);
        let revision = || {
            db.read(root, |tx| {
                tx.query_row("SELECT change_sequence FROM index_state", [], |row| {
                    row.get::<_, i64>(0)
                })
            })
            .unwrap()
        };
        let positions = repo
            .positions_batch(root, &photos, false, false, &stop)
            .unwrap();
        assert_eq!(revision(), 1, "one write transaction for both GPS rows");
        let mut updates: Vec<_> = photos
            .iter()
            .zip(positions)
            .map(|(photo, snapshot)| PlaceUpdate {
                photo: photo.clone(),
                fingerprint: snapshot.unwrap().unwrap().fingerprint,
                dataset: "a".repeat(64),
                resolved: None,
            })
            .collect();

        let original = updates[1].fingerprint.clone();
        updates[1].fingerprint.bytes += 1;
        assert!(repo.save_places_batch(root, &updates, &stop).is_err());
        assert_eq!(revision(), 1);
        assert!(
            repo.cached_position(root, &photos[0], &stop)
                .unwrap()
                .unwrap()
                .place_dataset
                .is_none()
        );
        updates[1].fingerprint = original;
        repo.save_places_batch(root, &updates, &stop).unwrap();
        assert_eq!(revision(), 2);

        // A fresh worker can reuse both current GPS rows and negative place results.
        let repo = SqlitePhotoGeo {
            database: db,
            coordinates: source.clone(),
        };
        let positions = repo
            .positions_batch(root, &photos, false, false, &stop)
            .unwrap();
        assert_eq!(source.calls.load(Ordering::SeqCst), 2);
        for position in positions {
            let position = position.unwrap().unwrap();
            assert!(position.resolved.is_none());
            assert_eq!(
                position.place_dataset.as_deref(),
                Some(updates[0].dataset.as_str())
            );
        }
    }

    #[test]
    fn geo_cache_has_foreign_key_is_searchable_recalculates_after_loss_and_never_writes_yaml() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("photo.jpg"), b"original").unwrap();
        let photo = LibraryFile::new("photo.jpg".into()).unwrap();
        let source = Arc::new(Source {
            calls: AtomicUsize::new(0),
        });
        let database = Arc::new(Database);
        let repo = SqlitePhotoGeo {
            database: database.clone(),
            coordinates: source.clone(),
        };
        let stop = AtomicBool::new(false);
        let snapshot = repo.inspect(root.path(), &photo, &stop).unwrap();
        assert!(matches!(snapshot.position, Position::Present(_)));
        repo.inspect(root.path(), &photo, &stop).unwrap();
        assert_eq!(source.calls.load(Ordering::SeqCst), 1);
        let resolved = ResolvedPlace {
            place: Place {
                id: 2950159,
                name: "Berlin".into(),
                ascii_name: "Berlin".into(),
                latitude: 52.52,
                longitude: 13.41,
                country_code: "DE".into(),
                admin1_code: "16".into(),
            },
            distance_meters: 0.,
            dataset_sha256: "a".repeat(64),
        };
        repo.save_place(root.path(), &photo, &snapshot.fingerprint, &resolved, &stop)
            .unwrap();
        assert_eq!(
            repo.inspect(root.path(), &photo, &stop)
                .unwrap()
                .resolved
                .unwrap()
                .place
                .name,
            "Berlin"
        );
        let locations = repo.locations(root.path(), &stop).unwrap();
        assert_eq!(locations.len(), 1);
        assert_eq!(
            (
                locations[0].country.as_str(),
                locations[0].place_name.as_str()
            ),
            ("DE", "Berlin")
        );
        assert_eq!(locations[0].photo, photo);
        assert_eq!(locations[0].country_name, "Deutschland");
        assert_eq!(locations[0].region.as_ref().unwrap().code, "16");
        assert!(repo.locations(root.path(), &AtomicBool::new(true)).is_err());
        database.transaction(root.path(),|tx|{let count:i64=tx.query_row("SELECT count(*) FROM geo_overview WHERE country_code='DE' AND place_name='Berlin'",[],|r|r.get(0))?;assert_eq!(count,1);let target:String=tx.query_row("SELECT \"table\" FROM pragma_foreign_key_list('media_geo')",[],|r|r.get(0))?;assert_eq!(target,"media");Ok(())}).unwrap();
        assert!(!root.path().join(photo.metadata_path().unwrap()).exists());
        assert_eq!(
            fs::read(root.path().join("photo.jpg")).unwrap(),
            b"original"
        );
        fs::write(root.path().join("photo.jpg"), b"changed original metadata").unwrap();
        assert!(
            repo.inspect(root.path(), &photo, &stop)
                .unwrap()
                .resolved
                .is_none()
        );
        assert_eq!(source.calls.load(Ordering::SeqCst), 2);
        assert!(
            repo.save_place(root.path(), &photo, &snapshot.fingerprint, &resolved, &stop)
                .is_err()
        );
        fs::remove_file(root.path().join(crate::library_db::FILE)).unwrap();
        repo.inspect(root.path(), &photo, &stop).unwrap();
        assert_eq!(source.calls.load(Ordering::SeqCst), 3);
        assert!(!root.path().join(photo.metadata_path().unwrap()).exists());
    }
}
