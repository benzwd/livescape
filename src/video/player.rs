use std::{path::Path, rc::Rc, time::Duration};

use crossbeam_channel::TryRecvError;
use ffmpeg_next::frame::Video;

use crate::AppResult;

use super::{
    decoder::DecodedFrame,
    hwaccel::{FrameTransfer, HwDecode},
    worker::{DecodeMessage, DecodeWorker},
};

const MAX_MESSAGES_PER_UPDATE: usize = 8;

const POLL_INTERVAL: Duration = Duration::from_millis(5);

pub(crate) struct PreparedVideo {
    worker: DecodeWorker,

    first_frame: DecodedFrame,
}

pub(crate) struct VideoPlayer {
    worker: DecodeWorker,

    current_frame: Rc<Video>,

    next_frame: Option<DecodedFrame>,

    generation: u64,

    finished: bool,
}

impl VideoPlayer {
    pub(crate) fn update(&mut self, time: f64) -> AppResult<()> {
        if self.finished {
            return Ok(());
        }

        let mut latest_frame = None;

        for _ in 0..MAX_MESSAGES_PER_UPDATE {
            if self.next_frame.is_none() {
                match self.worker.receiver().try_recv() {
                    Ok(DecodeMessage::Frame(frame)) => {
                        self.next_frame = Some(frame);
                    }

                    Ok(DecodeMessage::Finished) => {
                        self.finished = true;

                        println!("Video playback finished");

                        break;
                    }

                    Ok(DecodeMessage::Error(error)) => {
                        return Err(error.into());
                    }

                    Err(TryRecvError::Empty) => {
                        break;
                    }

                    Err(TryRecvError::Disconnected) => {
                        return Err("Decode worker disconnected".into());
                    }
                }
            }

            let Some(frame) = self.next_frame.as_ref() else {
                break;
            };

            if frame.timestamp > time {
                break;
            }

            latest_frame = self.next_frame.take();
        }

        if let Some(frame) = latest_frame {
            self.current_frame = Rc::new(frame.image);

            self.generation += 1;
        }

        Ok(())
    }

    pub(crate) fn next_timeout(&self, time: f64) -> Option<Duration> {
        if self.finished {
            return None;
        }

        match self.next_frame.as_ref() {
            Some(frame) => {
                let remaining = (frame.timestamp - time).max(0.0);

                Some(Duration::from_secs_f64(remaining))
            }

            None => Some(POLL_INTERVAL),
        }
    }

    pub(crate) fn current_frame(&self) -> Rc<Video> {
        Rc::clone(&self.current_frame)
    }

    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    pub(crate) fn is_finished(&self) -> bool {
        self.finished
    }

    pub(crate) fn prepare(
        path: &Path,
        looping: bool,
        hwdec: HwDecode,
        transfer: FrameTransfer,
    ) -> AppResult<PreparedVideo> {
        let worker = DecodeWorker::spawn(path, looping, hwdec, transfer)?;

        let first_frame = match worker.receiver().recv()? {
            DecodeMessage::Frame(frame) => frame,

            DecodeMessage::Finished => {
                return Err("Video finished before decoding \
                 its first frame"
                    .into());
            }

            DecodeMessage::Error(message) => {
                return Err(message.into());
            }
        };

        println!(
            "Prepared video initial frame: {:?}",
            first_frame.image.format(),
        );

        Ok(PreparedVideo {
            worker,
            first_frame,
        })
    }

    pub(crate) fn from_prepared(prepared: PreparedVideo) -> Self {
        let PreparedVideo {
            worker,
            first_frame,
        } = prepared;

        Self {
            worker,

            current_frame: Rc::new(first_frame.image),

            next_frame: None,

            generation: 0,

            finished: false,
        }
    }
}
