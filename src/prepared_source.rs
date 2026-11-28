use std::path::Path;

use image::DynamicImage;

use crate::{
    AppResult,
    media::MediaKind,
    renderers::scale::ScaleMode,
    source_config::SourceConfig,
    video::player::{PreparedVideo, VideoPlayer},
};

pub(crate) enum PreparedSource {
    Gradient,

    Image {
        image: DynamicImage,
        mode: ScaleMode,
    },

    Video {
        video: PreparedVideo,
        mode: ScaleMode,
    },
}

impl PreparedSource {
    pub(crate) fn load(
        image_path: Option<&Path>,
        video_path: Option<&Path>,
        config: SourceConfig,
    ) -> AppResult<Self> {
        match (image_path, video_path) {
            (Some(path), None) => {
                println!("Preparing image: {}", path.display(),);

                let image = image::open(path)?;

                let image = DynamicImage::ImageRgb8(image.into_rgb8());

                Ok(Self::Image {
                    image,
                    mode: config.mode,
                })
            }

            (None, Some(path)) => {
                println!("Preparing video: {}", path.display(),);

                let video =
                    VideoPlayer::prepare(path, config.looping, config.hwdec, config.transfer)?;

                Ok(Self::Video {
                    video,
                    mode: config.mode,
                })
            }

            (None, None) => Ok(Self::Gradient),

            (Some(_), Some(_)) => Err("Cannot load an image and \
                     a video simultaneously"
                .into()),
        }
    }

    pub(crate) fn load_path(path: &Path, config: SourceConfig) -> AppResult<Self> {
        if !path.is_file() {
            return Err(format!("Not a regular file: {}", path.display(),).into());
        }

        match MediaKind::detect(path)? {
            MediaKind::Image => Self::load(Some(path), None, config),

            MediaKind::Video => Self::load(None, Some(path), config),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_send<T: Send>() {}

    #[test]
    fn prepared_video_is_send() {
        assert_send::<PreparedVideo>();
    }

    #[test]
    fn prepared_source_is_send() {
        assert_send::<PreparedSource>();
    }

    #[test]
    fn source_config_is_send() {
        assert_send::<SourceConfig>();
    }

    #[test]
    fn transfer_gradient_between_threads() {
        let prepared = std::thread::spawn(|| PreparedSource::Gradient)
            .join()
            .unwrap();

        assert!(matches!(prepared, PreparedSource::Gradient,));
    }

    #[test]
    fn transfer_image_between_threads() {
        let prepared = std::thread::spawn(|| {
            let image = DynamicImage::new_rgb8(128, 64);

            PreparedSource::Image {
                image,
                mode: ScaleMode::Fill,
            }
        })
        .join()
        .unwrap();

        match prepared {
            PreparedSource::Image { image, mode } => {
                assert_eq!(image.width(), 128);

                assert_eq!(image.height(), 64);

                assert_eq!(mode, ScaleMode::Fill);
            }

            _ => panic!("Unexpected source"),
        }
    }
}
