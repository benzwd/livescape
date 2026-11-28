use std::os::fd::{AsFd, BorrowedFd};
use std::{
    fs, io,
    os::unix::{
        fs::DirBuilderExt,
        net::{UnixListener, UnixStream},
    },
    path::PathBuf,
};

use crate::AppResult;

use super::path::socket_path;

pub(crate) struct IpcServer {
    listener: UnixListener,

    path: PathBuf,
}

impl IpcServer {
    pub(crate) fn bind() -> AppResult<Self> {
        let path = socket_path()?;

        let directory = path.parent().ok_or("Invalid socket directory")?;

        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(directory)?;

        let listener = match UnixListener::bind(&path) {
            Ok(listener) => listener,

            Err(error) if error.kind() == io::ErrorKind::AddrInUse => {
                return Err(format!("IPC socket already exists: {}", path.display(),).into());
            }

            Err(error) => {
                return Err(error.into());
            }
        };

        println!("IPC server listening: {}", path.display(),);

        Ok(Self { listener, path })
    }

    pub(crate) fn set_nonblocking(&self, nonblocking: bool) -> io::Result<()> {
        self.listener.set_nonblocking(nonblocking)
    }

    pub(crate) fn accept_nonblocking(&self) -> io::Result<Option<UnixStream>> {
        match self.listener.accept() {
            Ok((stream, _)) => {
                stream.set_nonblocking(true)?;

                Ok(Some(stream))
            }

            Err(error) if error.kind() == io::ErrorKind::WouldBlock => Ok(None),

            Err(error) => Err(error),
        }
    }
}

impl Drop for IpcServer {
    fn drop(&mut self) {
        match fs::remove_file(&self.path) {
            Ok(()) => {
                println!("IPC socket removed: {}", self.path.display(),);
            }

            Err(error) if error.kind() == io::ErrorKind::NotFound => {}

            Err(error) => {
                eprintln!("Failed to remove IPC socket: {error}");
            }
        }
    }
}

impl AsFd for IpcServer {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.listener.as_fd()
    }
}
