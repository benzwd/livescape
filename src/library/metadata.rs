#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MediaMetadata {
    pub(crate) width: u32,
    pub(crate) height: u32,

    pub(crate) duration_seconds: Option<f64>,

    pub(crate) fps: Option<f64>,
}

impl MediaMetadata {
    pub(crate) fn image(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            duration_seconds: None,
            fps: None,
        }
    }

    pub(crate) fn video(
        width: u32,
        height: u32,
        duration_seconds: Option<f64>,
        fps: Option<f64>,
    ) -> Self {
        Self {
            width,
            height,
            duration_seconds,
            fps,
        }
    }

    pub(crate) fn aspect_ratio(&self) -> Option<f64> {
        if self.width == 0 || self.height == 0 {
            return None;
        }

        Some(self.width as f64 / self.height as f64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_metadata() {
        let metadata = MediaMetadata::image(1920, 1080);

        assert_eq!(metadata.width, 1920);
        assert_eq!(metadata.height, 1080);
        assert!(metadata.duration_seconds.is_none());
        assert!(metadata.fps.is_none());
    }

    #[test]
    fn video_metadata() {
        let metadata = MediaMetadata::video(3840, 2160, Some(15.0), Some(30.0));

        assert_eq!(metadata.width, 3840);
        assert_eq!(metadata.height, 2160);
        assert_eq!(metadata.duration_seconds, Some(15.0));
        assert_eq!(metadata.fps, Some(30.0));
    }

    #[test]
    fn video_with_unknown_duration() {
        let metadata = MediaMetadata::video(1920, 1080, None, Some(30.0));

        assert!(metadata.duration_seconds.is_none());
    }

    #[test]
    fn landscape_aspect_ratio() {
        let metadata = MediaMetadata::image(1920, 1080);

        assert_eq!(metadata.aspect_ratio(), Some(16.0 / 9.0),);
    }

    #[test]
    fn portrait_aspect_ratio() {
        let metadata = MediaMetadata::image(1080, 1920);

        assert_eq!(metadata.aspect_ratio(), Some(9.0 / 16.0),);
    }

    #[test]
    fn invalid_dimensions_have_no_aspect_ratio() {
        let metadata = MediaMetadata::image(1920, 0);

        assert!(metadata.aspect_ratio().is_none());
    }
}
