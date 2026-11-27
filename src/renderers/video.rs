use std::{cell::RefCell, rc::Rc};

use ffmpeg_next::format::Pixel;

use crate::{
    AppResult,
    video::{player::VideoPlayer, scaler::VideoScaler},
};

use super::{Frame, WallpaperRenderer, scale::ScaleMode};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ScalerKey {
    source_width: u32,
    source_height: u32,
    source_format: Pixel,

    target_width: u32,
    target_height: u32,
}

pub(crate) struct VideoRenderer {
    player: Rc<RefCell<VideoPlayer>>,
    mode: ScaleMode,

    scaler: Option<VideoScaler>,
    scaler_key: Option<ScalerKey>,

    cached_generation: Option<u64>,
}

impl VideoRenderer {
    pub(crate) fn new(player: Rc<RefCell<VideoPlayer>>, mode: ScaleMode) -> Self {
        Self {
            player,
            mode,
            scaler: None,
            scaler_key: None,
            cached_generation: None,
        }
    }

    fn draw(&mut self, frame: &mut Frame<'_>) -> AppResult<()> {
        let (generation, source) = {
            let player = self.player.borrow();

            (player.generation(), player.current_frame())
        };

        let width = frame.width as u32;
        let height = frame.height as u32;

        let key = ScalerKey {
            source_width: source.width(),
            source_height: source.height(),
            source_format: source.format(),

            target_width: width,
            target_height: height,
        };

        if self.scaler_key != Some(key) {
            self.scaler = Some(VideoScaler::new(source.as_ref(), width, height, self.mode)?);

            self.scaler_key = Some(key);
            self.cached_generation = None;

            println!("Video scaler initialized: {:?}", key,);
        }

        let scaler = self.scaler.as_mut().expect("Video scaler unavailable");

        if self.cached_generation != Some(generation) {
            scaler.scale(source.as_ref())?;

            self.cached_generation = Some(generation);
        }

        scaler.copy_to(frame.pixels, frame.stride);

        Ok(())
    }
}

impl WallpaperRenderer for VideoRenderer {
    fn initialize(&mut self, frame: &mut Frame<'_>) {
        self.draw(frame).expect("Failed to initialize video frame");
    }

    fn render(&mut self, frame: &mut Frame<'_>, _time: f32) {
        self.draw(frame).expect("Failed to render video frame");
    }

    fn is_animated(&self) -> bool {
        !self.player.borrow().is_finished()
    }
}
