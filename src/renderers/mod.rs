pub(crate) mod gradient;
pub(crate) mod image;
pub(crate) mod pixels;
pub(crate) mod scale;
pub(crate) mod video;

pub(crate) struct Frame<'a> {
    pub(crate) pixels: &'a mut [u8],
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) stride: usize,
}

pub(crate) trait WallpaperRenderer {
    fn initialize(&mut self, frame: &mut Frame<'_>);

    fn render(&mut self, frame: &mut Frame<'_>, time: f32);

    fn is_animated(&self) -> bool {
        true
    }
}
