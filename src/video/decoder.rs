use std::path::Path;

use ffmpeg_next as ffmpeg;

use ffmpeg::{codec, format, frame, media, software::scaling, util::format::pixel::Pixel};

use image::RgbImage;

use crate::AppResult;

pub(crate) struct DecodedFrame {
    pub(crate) image: RgbImage,
    pub(crate) timestamp: f64,
}

pub(crate) struct VideoDecoder {
    input: format::context::Input,
    decoder: codec::decoder::Video,
    scaler: scaling::Context,

    stream_index: usize,
    time_base: f64,
    frame_duration: f64,

    first_timestamp: Option<f64>,
    last_timestamp: Option<f64>,

    seek_timestamp: Option<i64>,
    eof_sent: bool,
}

impl VideoDecoder {
    pub(crate) fn open(path: &Path) -> AppResult<Self> {
        ffmpeg::init()?;

        let input = format::input(path)?;

        let stream = input
            .streams()
            .best(media::Type::Video)
            .ok_or(ffmpeg::Error::StreamNotFound)?;

        let stream_index = stream.index();
        let time_base = f64::from(stream.time_base());

        let frame_rate = f64::from(stream.avg_frame_rate());

        let frame_duration = if frame_rate.is_finite() && frame_rate > 0.0 {
            1.0 / frame_rate
        } else {
            1.0 / 30.0
        };

        let context = codec::context::Context::from_parameters(stream.parameters())?;

        let decoder = context.decoder().video()?;

        println!("Video resolution: {}x{}", decoder.width(), decoder.height(),);

        println!("Video pixel format: {:?}", decoder.format());

        println!("Video average frame rate: {:?}", stream.avg_frame_rate(),);

        println!("Video time base: {:?}", stream.time_base(),);

        let scaler = scaling::Context::get(
            decoder.format(),
            decoder.width(),
            decoder.height(),
            Pixel::RGB24,
            decoder.width(),
            decoder.height(),
            scaling::flag::Flags::BILINEAR,
        )?;

        Ok(Self {
            input,
            decoder,
            scaler,
            stream_index,
            time_base,
            frame_duration,
            first_timestamp: None,
            last_timestamp: None,
            seek_timestamp: None,
            eof_sent: false,
        })
    }

    pub(crate) fn frame_duration(&self) -> f64 {
        self.frame_duration
    }

    pub(crate) fn rewind(&mut self) -> AppResult<()> {
        let timestamp = self.seek_timestamp.unwrap_or(0);

        self.input.seek(timestamp, ..timestamp)?;

        self.decoder.flush();

        self.first_timestamp = None;
        self.last_timestamp = None;
        self.eof_sent = false;

        Ok(())
    }

    fn convert_frame(&mut self, decoded: &frame::Video) -> AppResult<RgbImage> {
        let mut rgb = frame::Video::empty();

        self.scaler.run(decoded, &mut rgb)?;

        frame_to_image(&rgb)
    }

    fn frame_timestamp(&mut self, decoded: &frame::Video) -> f64 {
        let timestamp = match decoded.timestamp() {
            Some(pts) => {
                let raw = pts as f64 * self.time_base;

                if self.seek_timestamp.is_none() {
                    self.seek_timestamp = Some((raw * 1_000_000.0).round() as i64);
                }

                let origin = *self.first_timestamp.get_or_insert_with(|| {
                    raw - self
                        .last_timestamp
                        .map(|last| last + self.frame_duration)
                        .unwrap_or(0.0)
                });

                (raw - origin).max(0.0)
            }

            None => self
                .last_timestamp
                .map(|last| last + self.frame_duration)
                .unwrap_or(0.0),
        };

        let timestamp = timestamp.max(self.last_timestamp.unwrap_or(0.0));

        self.last_timestamp = Some(timestamp);

        timestamp
    }

    pub(crate) fn next_frame(&mut self) -> AppResult<Option<DecodedFrame>> {
        let mut decoded = frame::Video::empty();

        loop {
            match self.decoder.receive_frame(&mut decoded) {
                Ok(()) => {
                    let timestamp = self.frame_timestamp(&decoded);

                    let image = self.convert_frame(&decoded)?;

                    return Ok(Some(DecodedFrame { image, timestamp }));
                }

                Err(ffmpeg::Error::Eof) => {
                    return Ok(None);
                }

                Err(ffmpeg::Error::Other { errno }) if errno == ffmpeg::error::EAGAIN => {}

                Err(error) => {
                    return Err(error.into());
                }
            }

            if self.eof_sent {
                return Err("Decoder requested input after EOF".into());
            }

            let packet = self.input.packets().find_map(|(stream, packet)| {
                if stream.index() == self.stream_index {
                    Some(packet)
                } else {
                    None
                }
            });

            match packet {
                Some(packet) => {
                    self.decoder.send_packet(&packet)?;
                }

                None => {
                    self.decoder.send_eof()?;
                    self.eof_sent = true;
                }
            }
        }
    }

    pub(crate) fn decode_first_frame(&mut self) -> AppResult<RgbImage> {
        let frame = self.next_frame()?.ok_or("No video frame available")?;

        Ok(frame.image)
    }
}

fn frame_to_image(frame: &frame::Video) -> AppResult<RgbImage> {
    let width = frame.width();
    let height = frame.height();

    let row_size = width as usize * 3;
    let stride = frame.stride(0);

    let data = frame.data(0);

    let mut pixels = Vec::with_capacity(row_size * height as usize);

    for y in 0..height as usize {
        let start = y * stride;
        let end = start + row_size;

        pixels.extend_from_slice(&data[start..end]);
    }

    let image = RgbImage::from_raw(width, height, pixels).ok_or("Invalid RGB frame dimensions")?;

    Ok(image)
}
