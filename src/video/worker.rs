use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use crossbeam_channel::{Receiver, SendTimeoutError, Sender, bounded};

use crate::AppResult;

use super::decoder::{DecodedFrame, VideoDecoder};
use super::hwaccel::{FrameTransfer, HwDecode};

const QUEUE_CAPACITY: usize = 3;

const SEND_TIMEOUT: Duration = Duration::from_millis(20);

pub(crate) enum DecodeMessage {
    Frame(DecodedFrame),
    Finished,
    Error(String),
}

pub(crate) struct DecodeWorker {
    receiver: Receiver<DecodeMessage>,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl DecodeWorker {
    pub(crate) fn spawn(
        path: &Path,
        looping: bool,
        hwdec: HwDecode,
        transfer: FrameTransfer,
    ) -> AppResult<Self> {
        let path = path.to_path_buf();

        let (sender, receiver) = bounded(QUEUE_CAPACITY);

        let stop = Arc::new(AtomicBool::new(false));

        let worker_stop = Arc::clone(&stop);
        let handle = thread::Builder::new()
            .name(String::from("livescape-decoder"))
            .spawn(move || {
                let result = decode_loop(path, looping, &sender, &worker_stop, hwdec, transfer);

                if let Err(error) = result {
                    send_message(
                        &sender,
                        &worker_stop,
                        DecodeMessage::Error(error.to_string()),
                    );
                }
            })?;

        Ok(Self {
            receiver,
            stop,
            handle: Some(handle),
        })
    }

    pub(crate) fn receiver(&self) -> &Receiver<DecodeMessage> {
        &self.receiver
    }
}

impl Drop for DecodeWorker {
    fn drop(&mut self) {
        println!("Stopping video decode worker");

        self.stop.store(true, Ordering::Relaxed);

        if let Some(handle) = self.handle.take()
            && handle.join().is_err()
        {
            eprintln!("Decode worker panicked");
        }

        println!("Video decode worker stopped");
        println!("Decode worker stopped");
    }
}

fn send_message(
    sender: &Sender<DecodeMessage>,
    stop: &AtomicBool,
    mut message: DecodeMessage,
) -> bool {
    loop {
        if stop.load(Ordering::Relaxed) {
            return false;
        }

        match sender.send_timeout(message, SEND_TIMEOUT) {
            Ok(()) => {
                return true;
            }

            Err(SendTimeoutError::Timeout(returned)) => {
                message = returned;
            }

            Err(SendTimeoutError::Disconnected(_)) => {
                return false;
            }
        }
    }
}

fn decode_loop(
    path: PathBuf,
    looping: bool,
    sender: &Sender<DecodeMessage>,
    stop: &AtomicBool,
    hwdec: HwDecode,
    transfer: FrameTransfer,
) -> AppResult<()> {
    let mut decoder = VideoDecoder::open_with_hwdec(&path, hwdec)?;

    decoder.set_frame_transfer(transfer);

    println!("Decode worker frame transfer: {transfer:?}");

    let mut timeline_offset = 0.0;
    let mut last_timestamp = None;
    let mut loop_count = 0u64;

    println!("Decode worker started");
    println!("Video looping: {}", looping);

    while !stop.load(Ordering::Relaxed) {
        match decoder.next_frame()? {
            Some(mut frame) => {
                last_timestamp = Some(frame.timestamp);

                frame.timestamp += timeline_offset;

                if !send_message(sender, stop, DecodeMessage::Frame(frame)) {
                    return Ok(());
                }
            }

            None => {
                let Some(last) = last_timestamp else {
                    return Err("No video frame available".into());
                };

                if !looping {
                    send_message(sender, stop, DecodeMessage::Finished);

                    return Ok(());
                }

                let duration = last + decoder.frame_duration();

                timeline_offset += duration;

                decoder.rewind()?;

                last_timestamp = None;
                loop_count += 1;

                println!("Decoder loop restarted: {}", loop_count,);
            }
        }
    }

    Ok(())
}
