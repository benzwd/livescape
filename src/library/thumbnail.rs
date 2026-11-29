use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
    path::PathBuf,
};

use image::{DynamicImage, codecs::jpeg::JpegEncoder, imageops::FilterType};

use crate::{AppResult, media::MediaKind, paths::AppPaths, video::decoder::VideoDecoder};

use super::entry::LibraryEntry;

const THUMBNAIL_WIDTH: u32 = 320;
const THUMBNAIL_HEIGHT: u32 = 180;
const JPEG_QUALITY: u8 = 85;
const CACHE_VERSION: u32 = 1;

fn cache_key(entry: &LibraryEntry) -> String {
    let mut hasher = DefaultHasher::new();

    CACHE_VERSION.hash(&mut hasher);

    entry.path.hash(&mut hasher);
    entry.size_bytes.hash(&mut hasher);
    entry.modified.hash(&mut hasher);

    format!("{:016x}", hasher.finish())
}

pub(crate) fn thumbnail_path(paths: &AppPaths, entry: &LibraryEntry) -> PathBuf {
    paths
        .thumbnails_dir()
        .join(format!("{}.jpg", cache_key(entry)))
}

pub(crate) fn load_preview(entry: &LibraryEntry) -> AppResult<DynamicImage> {
    match entry.kind {
        MediaKind::Image => Ok(image::open(&entry.path)?),

        MediaKind::Video => {
            let mut decoder = VideoDecoder::open(&entry.path)?;

            let frame = decoder.decode_first_frame()?;

            Ok(DynamicImage::ImageRgb8(frame))
        }
    }
}

fn resize_preview(image: &DynamicImage) -> DynamicImage {
    image.resize_to_fill(THUMBNAIL_WIDTH, THUMBNAIL_HEIGHT, FilterType::Triangle)
}

pub(crate) fn ensure_thumbnail(paths: &AppPaths, entry: &mut LibraryEntry) -> AppResult<PathBuf> {
    let destination = thumbnail_path(paths, entry);

    if destination.is_file() {
        entry.thumbnail = Some(destination.clone());

        return Ok(destination);
    }

    let preview = load_preview(entry)?;

    save_thumbnail(paths, entry, &preview)
}

pub(crate) fn save_thumbnail(
    paths: &AppPaths,
    entry: &mut LibraryEntry,
    preview: &DynamicImage,
) -> AppResult<PathBuf> {
    let destination = thumbnail_path(paths, entry);

    paths.ensure_thumbnails_dir()?;

    let thumbnail = resize_preview(preview).to_rgb8();

    let mut temporary = tempfile::NamedTempFile::new_in(paths.thumbnails_dir())?;

    {
        let mut encoder = JpegEncoder::new_with_quality(temporary.as_file_mut(), JPEG_QUALITY);

        encoder.encode_image(&thumbnail)?;
    }

    temporary.persist(&destination)?;

    entry.thumbnail = Some(destination.clone());

    Ok(destination)
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::{
        fs,
        time::{Duration, SystemTime},
    };

    use image::GenericImageView;

    fn create_entry(directory: &std::path::Path) -> LibraryEntry {
        let path = directory.join("wallpaper.png");

        let image = image::RgbImage::from_pixel(1920, 1080, image::Rgb([20, 100, 200]));

        image.save(&path).unwrap();

        LibraryEntry::from_path(&path).unwrap()
    }

    #[test]
    fn stable_cache_key() {
        let directory = tempfile::tempdir().unwrap();

        let entry = create_entry(directory.path());

        assert_eq!(cache_key(&entry), cache_key(&entry.clone()),);
    }

    #[test]
    fn cache_key_changes_with_file_size() {
        let directory = tempfile::tempdir().unwrap();

        let entry = create_entry(directory.path());

        let mut modified = entry.clone();

        modified.size_bytes += 1;

        assert_ne!(cache_key(&entry), cache_key(&modified),);
    }

    #[test]
    fn cache_key_changes_with_modification_time() {
        let directory = tempfile::tempdir().unwrap();

        let mut entry = create_entry(directory.path());

        entry.modified = Some(SystemTime::UNIX_EPOCH);

        let mut modified = entry.clone();

        modified.modified = Some(SystemTime::UNIX_EPOCH + Duration::from_secs(1));

        assert_ne!(cache_key(&entry), cache_key(&modified),);
    }

    #[test]
    fn load_image_preview() {
        let directory = tempfile::tempdir().unwrap();

        let entry = create_entry(directory.path());

        let preview = load_preview(&entry).unwrap();

        assert_eq!(preview.dimensions(), (1920, 1080),);
    }

    #[test]
    fn resize_landscape_preview() {
        let image = DynamicImage::new_rgb8(3840, 2160);

        let thumbnail = resize_preview(&image);

        assert_eq!(thumbnail.dimensions(), (320, 180),);
    }

    #[test]
    fn resize_portrait_preview() {
        let image = DynamicImage::new_rgb8(1080, 1920);

        let thumbnail = resize_preview(&image);

        assert_eq!(thumbnail.dimensions(), (320, 180),);
    }

    #[test]
    fn reject_corrupted_image() {
        let directory = tempfile::tempdir().unwrap();

        let path = directory.path().join("broken.png");

        fs::write(&path, b"invalid image").unwrap();

        let entry = LibraryEntry::from_path(&path).unwrap();

        assert!(load_preview(&entry).is_err());
    }
}
