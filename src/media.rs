use std::path::Path;

use crate::AppResult;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MediaKind {
    Image,
    Video,
}

impl MediaKind {
    pub(crate) fn detect(path: &Path) -> AppResult<Self> {
        let extension = path
            .extension()
            .and_then(|extension| extension.to_str())
            .ok_or("Missing file extension")?
            .to_ascii_lowercase();

        match extension.as_str() {
            "png" | "jpg" | "jpeg" => Ok(Self::Image),

            "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" => Ok(Self::Video),

            _ => Err(format!(
                "Unsupported media extension: \
                     {extension}"
            )
            .into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_png() {
        assert_eq!(
            MediaKind::detect(Path::new("wallpaper.png"),).unwrap(),
            MediaKind::Image,
        );
    }

    #[test]
    fn detect_jpeg_uppercase() {
        assert_eq!(
            MediaKind::detect(Path::new("wallpaper.JPG"),).unwrap(),
            MediaKind::Image,
        );
    }

    #[test]
    fn detect_mp4() {
        assert_eq!(
            MediaKind::detect(Path::new("wallpaper.mp4"),).unwrap(),
            MediaKind::Video,
        );
    }

    #[test]
    fn detect_webm() {
        assert_eq!(
            MediaKind::detect(Path::new("wallpaper.webm"),).unwrap(),
            MediaKind::Video,
        );
    }

    #[test]
    fn reject_unknown_extension() {
        assert!(MediaKind::detect(Path::new("wallpaper.txt"),).is_err());
    }

    #[test]
    fn reject_missing_extension() {
        assert!(MediaKind::detect(Path::new("wallpaper"),).is_err());
    }
}
