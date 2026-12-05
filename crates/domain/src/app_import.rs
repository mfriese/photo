//! Stable identity of a recording transferred from the companion app.
use crate::CaptureTime;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordingId(String);

impl RecordingId {
    pub fn parse(value: &str) -> Result<Self, String> {
        if value.len() != 36
            || !value.bytes().enumerate().all(|(i, b)| {
                if [8, 13, 18, 23].contains(&i) {
                    b == b'-'
                } else {
                    b.is_ascii_hexdigit()
                }
            })
            || value == "00000000-0000-0000-0000-000000000000"
        {
            return Err("Ungültige Aufnahme-UUID".into());
        }
        Ok(Self(value.to_ascii_lowercase()))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A fingerprint is accepted only after the transport has verified the actual bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordingIdentity {
    pub id: RecordingId,
    pub recorded_at: String,
    pub audio_sha256: String,
    pub photo_sha256: Option<String>,
}

impl RecordingIdentity {
    pub fn new(
        id: &str,
        recorded_at: &str,
        audio_sha256: &str,
        photo_sha256: Option<&str>,
    ) -> Result<Self, String> {
        let date = chrono::DateTime::parse_from_rfc3339(recorded_at)
            .map_err(|_| "Aufnahmedatum benötigt eine Zeitzone")?;
        CaptureTime::parse(
            &date.format("%Y:%m:%d %H:%M:%S").to_string(),
            "App-Aufnahme",
        )?;
        fn digest(value: &str) -> Result<String, String> {
            if value.len() != 64 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err("Ungültige SHA-256-Prüfsumme".into());
            }
            Ok(value.to_ascii_lowercase())
        }
        Ok(Self {
            id: RecordingId::parse(id)?,
            recorded_at: date.to_rfc3339(),
            audio_sha256: digest(audio_sha256)?,
            photo_sha256: photo_sha256.map(digest).transpose()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identity_normalizes_uuid_and_digest_but_preserves_recording_local_time() {
        let id = "ABCDEFAB-0000-4000-8000-000000000001";
        let identity =
            RecordingIdentity::new(id, "2026-12-05T10:30:00+01:00", &"A".repeat(64), None).unwrap();
        assert_eq!(identity.id.as_str(), id.to_ascii_lowercase());
        assert_eq!(identity.audio_sha256, "a".repeat(64));
        assert_eq!(identity.recorded_at, "2026-12-05T10:30:00+01:00");
        assert!(RecordingId::parse("../escape").is_err());
        assert!(RecordingIdentity::new(id, "2026-12-05T10:30:00", &"a".repeat(64), None).is_err());
    }
}

/// Conservative similarity for two oriented 9×8 RGBA previews, not a duplicate
/// deletion rule. Only called by app import after a narrow time match.
pub fn near_photo(a: &[[u8; 4]; 72], b: &[[u8; 4]; 72]) -> bool {
    fn hash(pixels: &[[u8; 4]; 72]) -> u64 {
        let luminance =
            |p: [u8; 4]| 299 * u32::from(p[0]) + 587 * u32::from(p[1]) + 114 * u32::from(p[2]);
        let mut hash = 0;
        for row in 0..8 {
            for col in 0..8 {
                hash = (hash << 1)
                    | u64::from(
                        luminance(pixels[row * 9 + col]) > luminance(pixels[row * 9 + col + 1]),
                    );
            }
        }
        hash
    }
    if (hash(a) ^ hash(b)).count_ones() > 3 {
        return false;
    }
    let mut total = 0u32;
    for (&a, &b) in a.iter().zip(b) {
        for (x, y) in a.into_iter().zip(b) {
            let difference = x.abs_diff(y);
            if difference > 18 {
                return false;
            }
            total += u32::from(difference);
        }
    }
    total <= 72 * 4 * 3
}

#[cfg(test)]
mod similarity_tests {
    use super::*;
    #[test]
    fn close_colours_can_match_but_a_shared_hash_alone_is_insufficient() {
        let a = [[100, 120, 140, 255]; 72];
        assert!(near_photo(&a, &[[101, 122, 141, 255]; 72]));
        assert!(!near_photo(&a, &[[150, 170, 190, 255]; 72]));
        let mut changed = a;
        changed[10] = [180, 120, 140, 255];
        assert!(!near_photo(&a, &changed));
    }
}
