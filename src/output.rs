use wayland_client::protocol::wl_output::{Transform, WlOutput};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct OutputId(pub(crate) u32);

pub(crate) struct Output {
    pub(crate) id: OutputId,
    pub(crate) proxy: WlOutput,

    pub(crate) name: Option<String>,
    pub(crate) description: Option<String>,

    pub(crate) width: i32,
    pub(crate) height: i32,
    pub(crate) refresh: i32,

    pub(crate) x: i32,
    pub(crate) y: i32,

    pub(crate) scale: i32,
    pub(crate) transform: Transform,

    pub(crate) ready: bool,
}

impl Output {
    pub(crate) fn new(id: OutputId, proxy: WlOutput) -> Self {
        Self {
            id,
            proxy,

            name: None,
            description: None,

            width: 0,
            height: 0,
            refresh: 0,

            x: 0,
            y: 0,

            scale: 1,
            transform: Transform::Normal,

            ready: false,
        }
    }

    pub(crate) fn refresh_hz(&self) -> f64 {
        self.refresh as f64 / 1000.0
    }

    pub(crate) fn oriented_size(&self) -> (i32, i32) {
        match self.transform {
            Transform::_90 | Transform::_270 | Transform::Flipped90 | Transform::Flipped270 => {
                (self.height, self.width)
            }

            _ => (self.width, self.height),
        }
    }
}
