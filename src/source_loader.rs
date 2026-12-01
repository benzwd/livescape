use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use calloop::ping::Ping;

use crossbeam_channel::{Receiver, RecvTimeoutError, SendTimeoutError, Sender, bounded};

use crate::{
    AppResult, prepared_source::PreparedSource, source_config::SourceConfig,
    source_target::SourceTarget, wallpaper_request::RequestOrigin,
};

const REQUEST_CAPACITY: usize = 1;

const RESULT_CAPACITY: usize = 1;

const CHANNEL_TIMEOUT: Duration = Duration::from_millis(20);

pub(crate) struct LoadRequest {
    pub(crate) id: u64,
    pub(crate) path: PathBuf,
    pub(crate) target: SourceTarget,
    pub(crate) config: SourceConfig,
    pub(crate) origin: RequestOrigin,
}

pub(crate) struct LoadResult {
    pub(crate) id: u64,
    pub(crate) path: PathBuf,
    pub(crate) target: SourceTarget,
    pub(crate) result: Result<PreparedSource, String>,
    pub(crate) origin: RequestOrigin,
}

pub(crate) struct SourceLoader {
    requests: Sender<LoadRequest>,

    results: Receiver<LoadResult>,

    stop: Arc<AtomicBool>,

    thread: Option<JoinHandle<()>>,
}

fn loader_loop(
    requests: Receiver<LoadRequest>,
    results: Sender<LoadResult>,
    stop: Arc<AtomicBool>,
    wakeup: Option<Ping>,
) {
    println!("Source loader started");

    while !stop.load(Ordering::Relaxed) {
        let request = match requests.recv_timeout(CHANNEL_TIMEOUT) {
            Ok(request) => request,

            Err(RecvTimeoutError::Timeout) => {
                continue;
            }

            Err(RecvTimeoutError::Disconnected) => {
                break;
            }
        };

        if stop.load(Ordering::Relaxed) {
            break;
        }

        println!(
            "Preparing wallpaper #{}: {}",
            request.id,
            request.path.display(),
        );

        let result = PreparedSource::load_path(&request.path, request.config)
            .map_err(|error| error.to_string());

        let message = LoadResult {
            id: request.id,

            path: request.path,

            target: request.target,
            origin: request.origin,

            result,
        };

        if !send_result(&results, &stop, message) {
            break;
        }

        if let Some(wakeup) = &wakeup {
            wakeup.ping();
        }
    }

    println!("Source loader stopped");
}

fn send_result(results: &Sender<LoadResult>, stop: &AtomicBool, mut message: LoadResult) -> bool {
    while !stop.load(Ordering::Relaxed) {
        match results.send_timeout(message, CHANNEL_TIMEOUT) {
            Ok(()) => {
                return true;
            }

            Err(SendTimeoutError::Timeout(value)) => {
                message = value;
            }

            Err(SendTimeoutError::Disconnected(_)) => {
                return false;
            }
        }
    }

    false
}

impl SourceLoader {
    pub(crate) fn new(wakeup: Option<Ping>) -> AppResult<Self> {
        let (request_tx, request_rx) = bounded(REQUEST_CAPACITY);

        let (result_tx, result_rx) = bounded(RESULT_CAPACITY);

        let stop = Arc::new(AtomicBool::new(false));

        let worker_stop = Arc::clone(&stop);

        let thread = thread::Builder::new()
            .name("livescape-loader".into())
            .spawn(move || {
                loader_loop(request_rx, result_tx, worker_stop, wakeup);
            })?;

        Ok(Self {
            requests: request_tx,

            results: result_rx,

            stop,

            thread: Some(thread),
        })
    }

    pub(crate) fn submit(&self, request: LoadRequest) -> AppResult<()> {
        self.requests
            .try_send(request)
            .map_err(|error| format!("Cannot submit wallpaper request: {error}").into())
    }

    pub(crate) fn receiver(&self) -> &Receiver<LoadResult> {
        &self.results
    }
}

impl Drop for SourceLoader {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);

        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            eprintln!("Source loader thread panicked");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::{
        renderers::scale::ScaleMode,
        video::hwaccel::{FrameTransfer, HwDecode},
    };

    fn test_config() -> SourceConfig {
        SourceConfig {
            mode: ScaleMode::Fill,

            looping: true,

            hwdec: HwDecode::None,

            transfer: FrameTransfer::Download,
        }
    }

    #[test]
    fn loader_starts_and_stops() {
        let loader = SourceLoader::new(None).unwrap();

        drop(loader);
    }

    #[test]
    fn loader_returns_missing_file_error() {
        let loader = SourceLoader::new(None).unwrap();

        loader
            .submit(LoadRequest {
                id: 42,

                path: PathBuf::from("/nonexistent/livescape-test.mp4"),

                config: test_config(),

                target: SourceTarget::All,

                origin: RequestOrigin::User,
            })
            .unwrap();

        let result = loader
            .receiver()
            .recv_timeout(Duration::from_secs(5))
            .unwrap();

        assert_eq!(result.id, 42);

        assert!(result.result.is_err());
    }

    #[test]
    fn loader_survives_failed_requests() {
        let loader = SourceLoader::new(None).unwrap();

        for id in 0..3 {
            loader
                .submit(LoadRequest {
                    id,

                    path: PathBuf::from("/nonexistent/livescape-test.png"),

                    config: test_config(),

                    target: SourceTarget::All,

                    origin: RequestOrigin::User,
                })
                .unwrap();

            let result = loader
                .receiver()
                .recv_timeout(Duration::from_secs(5))
                .unwrap();

            assert_eq!(result.id, id);

            assert!(result.result.is_err());
        }
    }

    #[test]
    fn loader_prepares_image() {
        let directory =
            std::env::temp_dir().join(format!("livescape-loader-test-{}", std::process::id(),));

        std::fs::create_dir_all(&directory).unwrap();

        let path = directory.join("test.png");

        image::RgbImage::new(128, 64).save(&path).unwrap();

        let loader = SourceLoader::new(None).unwrap();

        loader
            .submit(LoadRequest {
                id: 123,

                path: path.clone(),

                config: test_config(),

                target: SourceTarget::All,

                origin: RequestOrigin::User,
            })
            .unwrap();

        let result = loader
            .receiver()
            .recv_timeout(Duration::from_secs(5))
            .unwrap();

        drop(loader);

        std::fs::remove_file(&path).unwrap();

        std::fs::remove_dir(&directory).unwrap();

        assert_eq!(result.id, 123);

        assert_eq!(result.path, path);

        match result.result.unwrap() {
            PreparedSource::Image { image, mode } => {
                assert_eq!(image.width(), 128);

                assert_eq!(image.height(), 64);

                assert_eq!(mode, ScaleMode::Fill);
            }

            _ => panic!("Expected prepared image"),
        }
    }

    #[test]
    fn send_result_stops_when_channel_is_full() {
        let (tx, rx) = bounded(1);

        let stop = Arc::new(AtomicBool::new(false));

        tx.send(LoadResult {
            id: 1,

            path: PathBuf::new(),

            result: Ok(PreparedSource::Gradient),

            target: SourceTarget::All,

            origin: RequestOrigin::User,
        })
        .unwrap_or_else(|_| panic!("Cannot fill result channel"));

        let worker_stop = Arc::clone(&stop);

        let worker = std::thread::spawn(move || {
            send_result(
                &tx,
                &worker_stop,
                LoadResult {
                    id: 2,

                    path: PathBuf::new(),

                    result: Ok(PreparedSource::Gradient),

                    target: SourceTarget::All,

                    origin: RequestOrigin::User,
                },
            )
        });

        std::thread::sleep(Duration::from_millis(60));

        stop.store(true, Ordering::Relaxed);

        assert!(!worker.join().unwrap());

        let result = rx.try_recv().unwrap();

        assert_eq!(result.id, 1);
    }

    #[test]
    fn loader_wakes_event_loop() {
        use calloop::{EventLoop, ping::make_ping};

        let mut event_loop = EventLoop::<bool>::try_new().unwrap();

        let (ping, source) = make_ping().unwrap();

        event_loop
            .handle()
            .insert_source(source, |_, _, awakened| {
                *awakened = true;
            })
            .unwrap();

        let loader = SourceLoader::new(Some(ping)).unwrap();

        loader
            .submit(LoadRequest {
                id: 42,

                path: PathBuf::from("/nonexistent/livescape-test.mp4"),

                config: test_config(),

                target: SourceTarget::All,

                origin: RequestOrigin::Restore,
            })
            .unwrap();

        let mut awakened = false;

        event_loop
            .dispatch(Some(Duration::from_secs(5)), &mut awakened)
            .unwrap();

        assert!(awakened);

        let result = loader.receiver().try_recv().unwrap();

        assert_eq!(result.id, 42);
        assert_eq!(result.origin, RequestOrigin::Restore,);

        assert!(result.result.is_err());
    }

    #[test]
    fn loader_preserves_target() {
        let loader = SourceLoader::new(None).unwrap();

        let target = SourceTarget::Output("HDMI-A-1".into());

        loader
            .submit(LoadRequest {
                id: 42,

                path: PathBuf::from("/nonexistent/livescape-test.mp4"),

                target: target.clone(),

                config: test_config(),

                origin: RequestOrigin::User,
            })
            .unwrap();

        let result = loader
            .receiver()
            .recv_timeout(Duration::from_secs(5))
            .unwrap();

        assert_eq!(result.id, 42);

        assert_eq!(result.target, target);

        assert!(result.result.is_err());
    }
}
