use std::{
    io::{self, Read, Write},
    os::{
        fd::{AsFd, BorrowedFd},
        unix::net::UnixStream,
    },
};

use crate::{AppResult, state::AppState};

use super::{
    framing::{self, HEADER_SIZE},
    handler::handle_request,
    protocol::{Request, Response},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConnectionStatus {
    ReadingHeader,
    ReadingPayload,
    Writing,
    Finished,
}

pub(crate) struct IpcConnection {
    stream: UnixStream,

    header: [u8; HEADER_SIZE],
    header_offset: usize,

    payload: Vec<u8>,
    payload_offset: usize,

    response: Vec<u8>,
    response_offset: usize,

    status: ConnectionStatus,

    stop_requested: bool,
}

impl IpcConnection {
    pub(crate) fn new(stream: UnixStream) -> io::Result<Self> {
        stream.set_nonblocking(true)?;

        Ok(Self {
            stream,

            header: [0; HEADER_SIZE],
            header_offset: 0,

            payload: Vec::new(),
            payload_offset: 0,

            response: Vec::new(),
            response_offset: 0,

            status: ConnectionStatus::ReadingHeader,

            stop_requested: false,
        })
    }

    pub(crate) fn status(&self) -> ConnectionStatus {
        self.status
    }

    pub(crate) fn stop_requested(&self) -> bool {
        self.stop_requested
    }

    pub(crate) fn read_request(&mut self, state: &mut AppState) -> AppResult<()> {
        loop {
            match self.status {
                ConnectionStatus::ReadingHeader => {
                    match read_partial(&mut self.stream, &mut self.header, &mut self.header_offset)?
                    {
                        ReadProgress::Pending => {
                            return Ok(());
                        }

                        ReadProgress::Closed => {
                            self.status = ConnectionStatus::Finished;

                            return Ok(());
                        }

                        ReadProgress::Complete => {}
                    }

                    let size = framing::decode_header(self.header)?;

                    self.payload = vec![0; size];

                    self.status = ConnectionStatus::ReadingPayload;
                }

                ConnectionStatus::ReadingPayload => {
                    match read_partial(
                        &mut self.stream,
                        &mut self.payload,
                        &mut self.payload_offset,
                    )? {
                        ReadProgress::Pending => {
                            return Ok(());
                        }

                        ReadProgress::Closed => {
                            self.status = ConnectionStatus::Finished;

                            return Ok(());
                        }

                        ReadProgress::Complete => {}
                    }

                    self.prepare_response(state)?;

                    return Ok(());
                }

                _ => return Ok(()),
            }
        }
    }

    fn prepare_response(&mut self, state: &mut AppState) -> AppResult<()> {
        let response = match framing::decode::<Request>(&self.payload) {
            Ok(request) => {
                self.stop_requested = matches!(&request, Request::Stop);

                handle_request(request, state)
            }

            Err(error) => Response::Error {
                message: error.to_string(),
            },
        };

        self.response = framing::encode(&response)?;

        self.status = ConnectionStatus::Writing;

        Ok(())
    }

    pub(crate) fn write_response(&mut self) -> io::Result<()> {
        if self.status != ConnectionStatus::Writing {
            return Ok(());
        }

        while self.response_offset < self.response.len() {
            match self.stream.write(&self.response[self.response_offset..]) {
                Ok(0) => {
                    return Err(io::Error::new(
                        io::ErrorKind::WriteZero,
                        "Failed to write IPC response",
                    ));
                }

                Ok(bytes_written) => {
                    self.response_offset += bytes_written;
                }

                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    return Ok(());
                }

                Err(error) if error.kind() == io::ErrorKind::Interrupted => {
                    continue;
                }

                Err(error) => return Err(error),
            }
        }

        self.status = ConnectionStatus::Finished;

        Ok(())
    }
}

impl AsFd for IpcConnection {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.stream.as_fd()
    }
}

enum ReadProgress {
    Pending,
    Complete,
    Closed,
}

fn read_partial(
    stream: &mut UnixStream,
    buffer: &mut [u8],
    offset: &mut usize,
) -> io::Result<ReadProgress> {
    while *offset < buffer.len() {
        match stream.read(&mut buffer[*offset..]) {
            Ok(0) => {
                return Ok(ReadProgress::Closed);
            }

            Ok(bytes_read) => {
                *offset += bytes_read;
            }

            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                return Ok(ReadProgress::Pending);
            }

            Err(error) if error.kind() == io::ErrorKind::Interrupted => {
                continue;
            }

            Err(error) => return Err(error),
        }
    }

    Ok(ReadProgress::Complete)
}
