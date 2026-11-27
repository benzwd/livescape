use std::{cell::RefCell, rc::Rc};

use crate::{
    AppResult,
    video::{player::VideoPlayer, scaler::VideoScaler},
};

use super::{Frame, WallpaperRenderer, scale::ScaleMode};

pub(crate) struct VideoRenderer {
    player: Rc<RefCell<VideoPlayer>>,
    mode: ScaleMode,

    scaler: Option<VideoScaler>,
    scaler_dimensions: Option<(u32, u32, u32, u32)>,

    cached_generation: Option<u64>,
}

impl VideoRenderer {
    pub(crate) fn new(player: Rc<RefCell<VideoPlayer>>, mode: ScaleMode) -> Self {
        Self {
            player,
            mode,
            scaler: None,
            scaler_dimensions: None,
            cached_generation: None,
        }
    }

    fn draw(&mut self, frame: &mut Frame<'_>) -> AppResult<()> {
        let (generation, image) = {
            let player = self.player.borrow();

            (player.generation(), player.current_frame())
        };

        let rgb = image.as_rgb8().ok_or("Expected RGB24 video frame")?;

        let width = frame.width as u32;
        let height = frame.height as u32;

        let dimensions = (rgb.width(), rgb.height(), width, height);

        if self.scaler_dimensions != Some(dimensions) {
            self.scaler = Some(VideoScaler::new(
                rgb.width(),
                rgb.height(),
                width,
                height,
                self.mode,
            )?);

            self.scaler_dimensions = Some(dimensions);
            self.cached_generation = None;
        }

        let scaler = self.scaler.as_mut().expect("Video scaler unavailable");

        if self.cached_generation != Some(generation) {
            scaler.scale(rgb)?;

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
