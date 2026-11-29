use crate::{
    gpu::engine::GpuEngine, persistent_state::PersistentState, startup, state::AppState,
    wallpaper::WallpaperId,
};

#[derive(Default)]
pub(crate) struct HotplugTracker {
    known: Vec<WallpaperId>,
    pending: Vec<WallpaperId>,
}

impl HotplugTracker {
    pub(crate) fn new(state: &AppState) -> Self {
        Self {
            known: Self::active_ids(state),
            pending: Vec::new(),
        }
    }

    fn active_ids(state: &AppState) -> Vec<WallpaperId> {
        state
            .wallpapers
            .iter()
            .filter(|wallpaper| wallpaper.active)
            .map(|wallpaper| wallpaper.id)
            .collect()
    }

    pub(crate) fn update(&mut self, state: &AppState) {
        let active = Self::active_ids(state);

        self.pending.retain(|id| active.contains(id));

        for &id in &active {
            if !self.known.contains(&id) {
                println!("New wallpaper surface detected: {id:?}");

                self.pending.push(id);
            }
        }

        self.known = active;
    }

    pub(crate) fn restore_pending(
        &mut self,
        state: &mut AppState,
        mut gpu: Option<&mut GpuEngine<'_>>,
        persistent: &PersistentState,
    ) {
        for id in self.pending.drain(..) {
            let output = state
                .wallpapers
                .iter()
                .find(|wallpaper| wallpaper.active && wallpaper.id == id)
                .and_then(|wallpaper| {
                    state
                        .outputs
                        .iter()
                        .find(|output| output.id == wallpaper.output_id)
                })
                .and_then(|output| output.name.clone());

            let Some(output) = output else {
                continue;
            };

            startup::restore_connected_output(state, gpu.as_deref_mut(), persistent, &output);
        }
    }
}
