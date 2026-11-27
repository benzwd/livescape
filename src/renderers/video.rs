use std::{cell::RefCell, rc::Rc};

use image::RgbImage;

use crate::video::player::VideoPlayer;

use super::{
    Frame, WallpaperRenderer,
    pixels::copy_rgb_to_xrgb,
    scale::{ScaleMode, scale_image},
};

pub(crate) struct VideoRenderer {
    player: Rc<RefCell<VideoPlayer>>,
    mode: ScaleMode,
    cached_frame: Option<RgbImage>,
    cached_generation: Option<u64>,
}

impl VideoRenderer {
    pub(crate) fn new(player: Rc<RefCell<VideoPlayer>>, mode: ScaleMode) -> Self {
        Self {
            player,
            mode,
            cached_frame: None,
            cached_generation: None,
        }
    }

    fn draw(&mut self, frame: &mut Frame<'_>) {
        let (generation, image) = {
            let player = self.player.borrow();

            (player.generation(), player.current_frame())
        };

        let width = frame.width as u32;
        let height = frame.height as u32;

        let needs_scaling = self.cached_generation != Some(generation)
            || self
                .cached_frame
                .as_ref()
                .is_none_or(|cached| cached.dimensions() != (width, height));

        if needs_scaling {
            self.cached_frame = Some(scale_image(image.as_ref(), width, height, self.mode));

            self.cached_generation = Some(generation);
        }

        let cached = self
            .cached_frame
            .as_ref()
            .expect("Cached frame unavailable");

        copy_rgb_to_xrgb(cached, frame);
    }
}

impl WallpaperRenderer for VideoRenderer {
    fn initialize(&mut self, frame: &mut Frame<'_>) {
        self.draw(frame);
    }

    fn render(&mut self, frame: &mut Frame<'_>, _time: f32) {
        self.draw(frame);
    }

    fn is_animated(&self) -> bool {
        !self.player.borrow().is_finished()
    }
}
