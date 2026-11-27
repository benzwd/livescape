use std::{path::Path, rc::Rc};

use image::DynamicImage;

use crate::AppResult;

use super::decoder::{DecodedFrame, VideoDecoder};

pub(crate) struct VideoPlayer {
    decoder: VideoDecoder,
    current_frame: Rc<DynamicImage>,
    next_frame: Option<DecodedFrame>,
    generation: u64,
    finished: bool,
}

impl VideoPlayer {
    pub(crate) fn open(path: &Path) -> AppResult<Self> {
        let mut decoder = VideoDecoder::open(path)?;

        let first_frame = decoder.next_frame()?.ok_or("No video frame available")?;

        let next_frame = decoder.next_frame()?;

        let finished = next_frame.is_none();

        Ok(Self {
            decoder,
            current_frame: Rc::new(DynamicImage::ImageRgb8(first_frame.image)),
            next_frame,
            generation: 0,
            finished,
        })
    }

    pub(crate) fn update(&mut self, time: f64) -> AppResult<()> {
        while self
            .next_frame
            .as_ref()
            .is_some_and(|frame| frame.timestamp <= time)
        {
            let frame = self.next_frame.take().expect("Next frame unavailable");

            self.current_frame = Rc::new(DynamicImage::ImageRgb8(frame.image));

            self.generation += 1;

            self.next_frame = self.decoder.next_frame()?;

            if self.next_frame.is_none() {
                self.finished = true;

                println!("Video playback finished");
                break;
            }
        }

        Ok(())
    }

    pub(crate) fn current_frame(&self) -> Rc<DynamicImage> {
        Rc::clone(&self.current_frame)
    }

    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    pub(crate) fn is_finished(&self) -> bool {
        self.finished
    }
}
