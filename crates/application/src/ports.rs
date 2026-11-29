//! Application boundary contracts. No GUI or concrete adapter types.
use crate::domain::Media;
/// Read-only repository port owned by the application core.
pub trait MediaRepository: Send + Sync + 'static {
    /// Optional last-known inventory for an immediate, provisional first render.
    fn cached_media(&self, _root: &std::path::Path) -> Result<Option<Vec<Media>>, String> {
        Ok(None)
    }
    /// Publish a completed, fully readable collection snapshot as a disposable cache.
    fn store_collection_inventory(
        &self,
        _root: &std::path::Path,
        _paths: &[std::path::PathBuf],
        _cancel: &std::sync::atomic::AtomicBool,
    ) -> Result<(), String> {
        Ok(())
    }
    /// Shallow read-only directory index. None preserves compatibility with flat repositories.
    fn partitions(&self, _root: &std::path::Path) -> Result<Option<Vec<String>>, String> {
        Ok(None)
    }
    /// Read one indexed directory, or only root files for the empty partition.
    fn scan_partition(
        &self,
        root: &std::path::Path,
        _partition: &str,
        cancel: &std::sync::atomic::AtomicBool,
    ) -> (Vec<Media>, usize) {
        self.scan_cancellable(root, cancel)
    }
    /// Stream a partition in bounded batches. The callback also receives entry counts when a
    /// traversed section contains no supported media, so callers can report forward progress.
    /// Returns false when the adapter or caller stopped before the partition was complete.
    fn scan_partition_streaming(
        &self,
        root: &std::path::Path,
        partition: &str,
        cancel: &std::sync::atomic::AtomicBool,
        emit: &mut dyn FnMut(Vec<Media>, usize, usize) -> bool,
    ) -> bool {
        let (items, errors) = self.scan_partition(root, partition, cancel);
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            return false;
        }
        let inspected = items.len();
        emit(items, errors, inspected)
    }
    fn scan(&self, root: &std::path::Path) -> (Vec<Media>, usize);
    /// Override for cooperative cancellation. The session still bounds non-cooperative adapters.
    fn scan_cancellable(
        &self,
        root: &std::path::Path,
        cancel: &std::sync::atomic::AtomicBool,
    ) -> (Vec<Media>, usize) {
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            return (Vec::new(), 0);
        }
        self.scan(root)
    }
}

/// Framework-independent pixels at the image adapter boundary.
pub struct DecodedImage {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}
impl DecodedImage {
    pub fn new(width: u32, height: u32, rgba: Vec<u8>) -> Result<Self, String> {
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|n| n.checked_mul(4));
        if width == 0 || height == 0 || expected != Some(rgba.len()) {
            return Err("Ungültige RGBA-Abmessungen oder Pixelzahl".into());
        }
        Ok(Self {
            width,
            height,
            rgba,
        })
    }
    pub fn width(&self) -> u32 {
        self.width
    }
    pub fn height(&self) -> u32 {
        self.height
    }
    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }
}
pub trait ImageDecoder: Send + Sync + 'static {
    fn decode(&self, path: &std::path::Path, turns: u8) -> Result<DecodedImage, String>;
    /// Preview request; production adapters must bound both dimensions by max_edge.
    fn decode_preview(
        &self,
        path: &std::path::Path,
        turns: u8,
        max_edge: u32,
    ) -> Result<DecodedImage, String> {
        let image = self.decode(path, turns)?;
        if max_edge == 0 || image.width() > max_edge || image.height() > max_edge {
            return Err("Bildadapter kann die angeforderte Vorschauauflösung nicht liefern".into());
        }
        Ok(image)
    }
}
pub trait MediaOpener: Send + Sync + 'static {
    fn open(&self, path: &std::path::Path) -> Result<(), String>;
    /// Reveal the authoritative media record. Production adapters resolve basename collisions.
    fn reveal_record(
        &self,
        root: &std::path::Path,
        file: &crate::domain::tags::LibraryFile,
    ) -> Result<(), String> {
        self.reveal(&root.join(file.metadata_path()?))
    }
    /// Select the media in the system file manager without opening its contents.
    fn reveal(&self, path: &std::path::Path) -> Result<(), String>;
}

pub trait OrientationWriter: Send + Sync + 'static {
    fn write_rotation(&self, path: &std::path::Path, turns: u8) -> Result<(), String>;
}

pub struct VideoFrame {
    pub image: DecodedImage,
    pub seconds: f64,
}
pub trait VideoPreviewSource: Send + Sync + 'static {
    fn duration(&self, path: &std::path::Path) -> Result<f64, String>;
    fn frame_at(&self, path: &std::path::Path, seconds: f64) -> Result<VideoFrame, String>;
    /// Some containers have no frame at zero. Reuse bounded storyboard positions.
    fn preview_frame(&self, path: &std::path::Path) -> Result<VideoFrame, String> {
        match self.frame_at(path, 0.) {
            Ok(frame) => Ok(frame),
            Err(first_error) => {
                let times = self
                    .duration(path)
                    .and_then(crate::storyboard::sample_times);
                if let Ok(times) = times {
                    for seconds in times {
                        if let Ok(frame) = self.frame_at(path, seconds) {
                            return Ok(frame);
                        }
                    }
                }
                Err(first_error)
            }
        }
    }
}

/// Native playback UI is invoked on the desktop UI thread; loading is asynchronous.
pub trait VideoPlayer: Send + Sync + 'static {
    fn play(&self, path: &std::path::Path) -> Result<(), String>;
}

/// Reversible OS operation; callers provide their workflow-specific verification.
pub trait Trash: Send + Sync + 'static {
    fn move_to_trash(&self, path: &std::path::Path) -> Result<(), String>;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decoded_pixels_cannot_cross_the_port_with_inconsistent_dimensions() {
        for (w, h, data) in [
            (0, 1, vec![]),
            (1, 0, vec![]),
            (2, 2, vec![0; 15]),
            (u32::MAX, u32::MAX, vec![]),
        ] {
            assert!(DecodedImage::new(w, h, data).is_err());
        }
        let image = DecodedImage::new(1, 1, vec![1, 2, 3, 255]).unwrap();
        assert_eq!((image.width(), image.height()), (1, 1));
        assert_eq!(image.rgba(), &[1, 2, 3, 255]);
    }
}

#[cfg(test)]
mod video_preview_tests {
    use super::*;
    struct DelayedFirstFrame;
    impl VideoPreviewSource for DelayedFirstFrame {
        fn duration(&self, _: &std::path::Path) -> Result<f64, String> {
            Ok(12.)
        }
        fn frame_at(&self, _: &std::path::Path, seconds: f64) -> Result<VideoFrame, String> {
            if seconds == 0. {
                return Err("Kein Bild am Containeranfang".into());
            }
            Ok(VideoFrame {
                seconds,
                image: DecodedImage::new(1, 1, vec![0, 0, 0, 255]).unwrap(),
            })
        }
    }
    #[test]
    fn thumbnail_uses_storyboard_position_when_zero_has_no_frame() {
        let frame = DelayedFirstFrame
            .preview_frame(std::path::Path::new("fixture.mp4"))
            .unwrap();
        assert_eq!(frame.seconds, 1.);
    }
}
