use crate::{
    AppResult,
    backend::RenderBackend,
    config::Config,
    gpu::engine::GpuEngine,
    media::MediaKind,
    media_path::{ResolvedWallpaper, resolve_wallpaper},
    persistent_state::PersistentState,
    source::WallpaperSource,
    source_switch,
    source_target::SourceTarget,
    state::AppState,
    video::hwaccel::HwDecode,
};

pub(crate) fn has_explicit_media(config: &Config) -> bool {
    config.image.is_some() || config.video.is_some()
}

fn restore_global_path(config: &mut Config, persistent: &PersistentState) -> AppResult<()> {
    let resolved = resolve_wallpaper(persistent.wallpaper.path.as_deref())?;

    match resolved {
        ResolvedWallpaper::Gradient => {
            config.image = None;
            config.video = None;
        }

        ResolvedWallpaper::Media { path, kind } => match kind {
            MediaKind::Image => {
                config.image = Some(path);
                config.video = None;
            }

            MediaKind::Video => {
                config.image = None;
                config.video = Some(path);
            }
        },
    }

    Ok(())
}

fn validate_startup_media(config: &Config) -> AppResult<()> {
    config.validate()?;

    if matches!(config.backend, RenderBackend::Egl) {
        if config.image.is_some() {
            return Err("Static images are not supported by the EGL backend yet".into());
        }

        if config.video.is_some() && matches!(config.hwdec, HwDecode::None) {
            return Err("EGL video rendering requires hardware decoding".into());
        }
    }

    Ok(())
}

fn load_source(config: &Config) -> AppResult<WallpaperSource> {
    validate_startup_media(config)?;

    WallpaperSource::load(
        config.image.as_deref(),
        config.video.as_deref(),
        config.mode,
        !config.no_loop,
        config.hwdec,
        config.gpu_transfer.frame_transfer(),
    )
}

pub(crate) fn load_initial_source(
    config: &mut Config,
    persistent: &PersistentState,
) -> AppResult<WallpaperSource> {
    config.validate()?;

    if has_explicit_media(config) {
        if let Some(path) = config.image.as_mut() {
            *path = path.canonicalize()?;
        }

        if let Some(path) = config.video.as_mut() {
            *path = path.canonicalize()?;
        }

        return load_source(config);
    }

    let result = restore_global_path(config, persistent).and_then(|()| load_source(config));

    match result {
        Ok(source) => {
            if let Some(path) = config.image.as_ref().or(config.video.as_ref()) {
                println!("Restored global wallpaper: {}", path.display(),);
            }

            Ok(source)
        }

        Err(error) => {
            eprintln!("Failed to restore global wallpaper: {error}");

            eprintln!("Falling back to the built-in gradient");

            config.image = None;
            config.video = None;

            load_source(config)
        }
    }
}

pub(crate) fn restore_output(
    state: &mut AppState,
    gpu: Option<&mut GpuEngine<'_>>,
    output: &str,
    resolved: ResolvedWallpaper,
) -> AppResult<()> {
    let target = SourceTarget::Output(output.to_owned());

    let wallpaper_ids = state.wallpapers_for_target(&target)?;

    match resolved {
        ResolvedWallpaper::Gradient => {
            let source = WallpaperSource::Gradient;

            let new_source_id = state.sources.next_id();

            if let Some(gpu) = gpu {
                gpu.replace_source(state, new_source_id, &source, &wallpaper_ids)?;
            }

            let actual_source_id = state.replace_source(source, None, &target, &wallpaper_ids);

            debug_assert_eq!(actual_source_id, new_source_id,);

            println!("Restored gradient for output {output}");
        }

        ResolvedWallpaper::Media { path, kind } => {
            source_switch::validate_source(state, kind)?;

            println!("Restoring wallpaper for {}: {}", output, path.display(),);

            let id = state.request_restoration(path, target);

            println!("Queued restoration request #{id}");
        }
    }

    Ok(())
}

pub(crate) fn restore_connected_output(
    state: &mut AppState,
    gpu: Option<&mut GpuEngine<'_>>,
    persistent: &PersistentState,
    output: &str,
) {
    let Some(assignment) = persistent.outputs.get(output) else {
        return;
    };

    println!("Restoring reconnected output: {output}");

    let result = resolve_wallpaper(assignment.path.as_deref())
        .and_then(|resolved| restore_output(state, gpu, output, resolved));

    if let Err(error) = result {
        eprintln!("Failed to restore reconnected output {output}: {error}");
    }
}

pub(crate) fn restore_output_assignments(
    state: &mut AppState,
    mut gpu: Option<&mut GpuEngine<'_>>,
    persistent: &PersistentState,
    explicit_media: bool,
) {
    if explicit_media {
        println!("Skipping saved output assignments: explicit CLI media");

        return;
    }

    for (output, assignment) in &persistent.outputs {
        let target = SourceTarget::Output(output.clone());

        if state.wallpapers_for_target(&target).is_err() {
            println!("Skipping inactive output: {output}");

            continue;
        }

        let result = resolve_wallpaper(assignment.path.as_deref())
            .and_then(|resolved| restore_output(state, gpu.as_deref_mut(), output, resolved));

        if let Err(error) = result {
            eprintln!("Failed to restore wallpaper for {}: {}", output, error,);

            eprintln!("Keeping the global wallpaper on {output}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::{fs, path::PathBuf};

    use clap::Parser;

    use crate::{config::DaemonArgs, persistent_config::PersistentConfig};

    #[derive(Parser)]
    struct TestCli {
        #[command(flatten)]
        daemon: DaemonArgs,
    }

    fn config(args: &[&str]) -> Config {
        let args = TestCli::try_parse_from(std::iter::once("rustwall").chain(args.iter().copied()))
            .unwrap();

        Config::resolve(args.daemon, PersistentConfig::default()).unwrap()
    }

    #[test]
    fn no_explicit_media_by_default() {
        let config = config(&[]);

        assert!(!has_explicit_media(&config));
    }

    #[test]
    fn detect_explicit_video() {
        let config = config(&["--video", "/tmp/bg.mp4"]);

        assert!(has_explicit_media(&config));
    }

    #[test]
    fn detect_explicit_image() {
        let config = config(&["--image", "/tmp/bg.png"]);

        assert!(has_explicit_media(&config));
    }

    #[test]
    fn restore_default_gradient() {
        let mut config = config(&[]);

        let persistent = PersistentState::default();

        restore_global_path(&mut config, &persistent).unwrap();

        assert!(config.image.is_none());
        assert!(config.video.is_none());
    }

    #[test]
    fn restore_video_path() {
        let directory = tempfile::tempdir().unwrap();

        let path = directory.path().join("bg.mp4");

        fs::write(&path, []).unwrap();

        let mut persistent = PersistentState::default();

        persistent.set_global(Some(path.clone()));

        let mut config = config(&[]);

        restore_global_path(&mut config, &persistent).unwrap();

        assert_eq!(config.video, Some(path.canonicalize().unwrap()),);

        assert!(config.image.is_none());
    }

    #[test]
    fn restore_image_path() {
        let directory = tempfile::tempdir().unwrap();

        let path = directory.path().join("bg.png");

        fs::write(&path, []).unwrap();

        let mut persistent = PersistentState::default();

        persistent.set_global(Some(path.clone()));

        let mut config = config(&[]);

        restore_global_path(&mut config, &persistent).unwrap();

        assert_eq!(config.image, Some(path.canonicalize().unwrap()),);

        assert!(config.video.is_none());
    }

    #[test]
    fn missing_persistent_media_falls_back_to_gradient() {
        let directory = tempfile::tempdir().unwrap();

        let mut persistent = PersistentState::default();

        persistent.set_global(Some(directory.path().join("missing.mp4")));

        let mut config = config(&[]);

        let source = load_initial_source(&mut config, &persistent).unwrap();

        assert!(matches!(source, WallpaperSource::Gradient));

        assert!(config.image.is_none());
        assert!(config.video.is_none());
    }

    #[test]
    fn missing_explicit_media_is_an_error() {
        let directory = tempfile::tempdir().unwrap();

        let missing = directory.path().join("missing.mp4");

        let mut config = config(&[]);

        config.video = Some(missing);

        let result = load_initial_source(&mut config, &PersistentState::default());

        assert!(result.is_err());
    }

    #[test]
    fn explicit_media_takes_priority() {
        let directory = tempfile::tempdir().unwrap();

        let path = directory.path().join("explicit.png");

        image::RgbImage::new(2, 2).save(&path).unwrap();

        let mut persistent = PersistentState::default();

        persistent.set_global(Some(PathBuf::from("/missing/saved.mp4")));

        let mut config = config(&[]);

        config.image = Some(path.clone());

        let source = load_initial_source(&mut config, &persistent).unwrap();

        assert!(matches!(source, WallpaperSource::Image { .. }));

        assert_eq!(config.image, Some(path.canonicalize().unwrap()),);
    }

    #[test]
    fn incompatible_persistent_image_falls_back() {
        let directory = tempfile::tempdir().unwrap();

        let path = directory.path().join("bg.png");

        fs::write(&path, []).unwrap();

        let mut persistent = PersistentState::default();

        persistent.set_global(Some(path));

        let mut config = config(&["--backend", "egl"]);

        let source = load_initial_source(&mut config, &persistent).unwrap();

        assert!(matches!(source, WallpaperSource::Gradient));

        assert!(config.image.is_none());
    }

    #[test]
    fn corrupted_persistent_image_falls_back() {
        let directory = tempfile::tempdir().unwrap();

        let path = directory.path().join("corrupted.png");

        fs::write(&path, b"not an image").unwrap();

        let mut persistent = PersistentState::default();

        persistent.set_global(Some(path));

        let mut config = config(&[]);

        let source = load_initial_source(&mut config, &persistent).unwrap();

        assert!(matches!(source, WallpaperSource::Gradient));

        assert!(config.image.is_none());
    }
}
