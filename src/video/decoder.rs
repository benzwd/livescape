use std::path::Path;

use ffmpeg_next as ffmpeg;

use ffmpeg::{codec, format, frame, media, software::scaling, util::format::pixel::Pixel};

use image::RgbImage;

use crate::AppResult;

pub(crate) struct VideoDecoder {
    input: format::context::Input,
    decoder: codec::decoder::Video,
    scaler: scaling::Context,
    stream_index: usize,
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

        let context = codec::context::Context::from_parameters(stream.parameters())?;

        let decoder = context.decoder().video()?;

        println!("Video resolution: {}x{}", decoder.width(), decoder.height(),);

        println!("Video pixel format: {:?}", decoder.format(),);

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
        })
    }

    fn convert_frame(&mut self, decoded: &frame::Video) -> AppResult<RgbImage> {
        let mut rgb = frame::Video::empty();

        self.scaler.run(decoded, &mut rgb)?;

        frame_to_image(&rgb)
    }

    pub(crate) fn decode_first_frame(&mut self) -> AppResult<RgbImage> {
        let mut decoded = frame::Video::empty();

        for (stream, packet) in self.input.packets() {
            if stream.index() != self.stream_index {
                continue;
            }

            self.decoder.send_packet(&packet)?;

            match self.decoder.receive_frame(&mut decoded) {
                Ok(()) => {
                    return self.convert_frame(&decoded);
                }

                Err(ffmpeg::Error::Other { errno }) if errno == ffmpeg::error::EAGAIN => {
                    continue;
                }

                Err(error) => {
                    return Err(error.into());
                }
            }
        }

        self.decoder.send_eof()?;

        self.decoder.receive_frame(&mut decoded)?;

        self.convert_frame(&decoded)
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
