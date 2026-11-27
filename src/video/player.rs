use std::{path::Path, rc::Rc};

use image::DynamicImage;

use crate::AppResult;

use super::decoder::{DecodedFrame, VideoDecoder};

pub(crate) struct VideoPlayer {
    decoder: VideoDecoder,

    current_frame: Rc<DynamicImage>,
    current_timestamp: f64,

    next_frame: Option<DecodedFrame>,

    generation: u64,

    looping: bool,
    loop_start: f64,
    loop_count: u64,

    finished: bool,
}

impl VideoPlayer {
    pub(crate) fn open(path: &Path, looping: bool) -> AppResult<Self> {
        let mut decoder = VideoDecoder::open(path)?;

        let first_frame = decoder.next_frame()?.ok_or("No video frame available")?;

        let current_timestamp = first_frame.timestamp;

        let current_frame = Rc::new(DynamicImage::ImageRgb8(first_frame.image));

        let next_frame = decoder.next_frame()?;

        println!("Video looping: {}", looping);

        Ok(Self {
            decoder,
            current_frame,
            current_timestamp,
            next_frame,
            generation: 0,
            looping,
            loop_start: 0.0,
            loop_count: 0,
            finished: false,
        })
    }

    fn restart(&mut self) -> AppResult<()> {
        self.decoder.rewind()?;

        let first_frame = self
            .decoder
            .next_frame()?
            .ok_or("No video frame after rewind")?;

        self.current_timestamp = first_frame.timestamp;

        self.current_frame = Rc::new(DynamicImage::ImageRgb8(first_frame.image));

        self.next_frame = self.decoder.next_frame()?;

        self.generation += 1;
        self.loop_count += 1;

        println!("Video loop restarted: {}", self.loop_count,);

        Ok(())
    }

    pub(crate) fn update(&mut self, time: f64) -> AppResult<()> {
        if self.finished {
            return Ok(());
        }

        let playback_time = (time - self.loop_start).max(0.0);

        while self
            .next_frame
            .as_ref()
            .is_some_and(|frame| frame.timestamp <= playback_time)
        {
            let frame = self.next_frame.take().expect("Next frame unavailable");

            self.current_timestamp = frame.timestamp;

            self.current_frame = Rc::new(DynamicImage::ImageRgb8(frame.image));

            self.generation += 1;

            self.next_frame = self.decoder.next_frame()?;
        }

        if self.next_frame.is_none() {
            let duration = self.current_timestamp + self.decoder.frame_duration();

            if playback_time >= duration {
                if self.looping {
                    self.restart()?;

                    self.loop_start = time;
                } else {
                    self.finished = true;

                    println!("Video playback finished");
                }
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
