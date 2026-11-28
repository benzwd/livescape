use std::{cell::RefCell, collections::HashMap, io, os::fd::AsFd, rc::Rc, time::Duration};

use calloop::{
    Interest, LoopHandle, Mode, PostAction, RegistrationToken,
    generic::Generic,
    timer::{TimeoutAction, Timer},
};

use crate::{AppResult, state::AppState};

use super::{
    connection::{ConnectionStatus, IpcConnection},
    server::IpcServer,
};

const MAX_CONNECTIONS: usize = 32;

const MAX_ACCEPTS_PER_EVENT: usize = 8;

const CONNECTION_TIMEOUT: Duration = Duration::from_secs(5);

type ConnectionId = u64;

type SharedConnections = Rc<RefCell<Connections>>;

struct ConnectionTokens {
    io: RegistrationToken,

    timer: RegistrationToken,
}

#[derive(Default)]
struct Connections {
    next_id: ConnectionId,

    active: HashMap<ConnectionId, ConnectionTokens>,
}

pub(crate) struct IpcRuntime {
    handle: LoopHandle<'static, AppState>,

    listener: Option<RegistrationToken>,

    connections: SharedConnections,
}

impl IpcRuntime {
    pub(crate) fn shutdown(&mut self) {
        if let Some(token) = self.listener.take() {
            self.handle.remove(token);
        }

        let connections = std::mem::take(&mut self.connections.borrow_mut().active);

        for (_, tokens) in connections {
            self.handle.remove(tokens.io);

            self.handle.remove(tokens.timer);
        }
    }
}

impl Drop for IpcRuntime {
    fn drop(&mut self) {
        self.shutdown();
    }
}

pub(crate) fn init_ipc(handle: &LoopHandle<'static, AppState>) -> AppResult<IpcRuntime> {
    let server = IpcServer::bind()?;

    server.set_nonblocking(true)?;

    let connections = Rc::new(RefCell::new(Connections::default()));

    let callback_connections = Rc::clone(&connections);

    let callback_handle = handle.clone();

    let listener = handle.insert_source(
        Generic::new(server, Interest::READ, Mode::Level),
        move |_, server, _state| {
            for _ in 0..MAX_ACCEPTS_PER_EVENT {
                let stream = match server.accept_nonblocking() {
                    Ok(Some(stream)) => stream,

                    Ok(None) => break,

                    Err(error) if error.kind() == io::ErrorKind::Interrupted => {
                        continue;
                    }

                    Err(error) => {
                        eprintln!("IPC accept error: {error}");

                        break;
                    }
                };

                if callback_connections.borrow().active.len() >= MAX_CONNECTIONS {
                    drop(stream);

                    continue;
                }

                let result =
                    IpcConnection::new(stream)
                        .map_err(Into::into)
                        .and_then(|connection| {
                            register_connection(&callback_handle, connection, &callback_connections)
                        });

                if let Err(error) = result {
                    eprintln!("IPC registration error: {error}");
                }
            }

            Ok(PostAction::Continue)
        },
    )?;

    println!("IPC event source initialized");

    Ok(IpcRuntime {
        handle: handle.clone(),

        listener: Some(listener),

        connections,
    })
}

fn register_connection(
    handle: &LoopHandle<'static, AppState>,
    connection: IpcConnection,
    connections: &SharedConnections,
) -> AppResult<()> {
    let id = {
        let mut connections = connections.borrow_mut();

        let id = connections.next_id;

        connections.next_id += 1;

        id
    };

    let fd = connection.as_fd().try_clone_to_owned()?;

    let connection = Rc::new(RefCell::new(connection));

    let read_connection = Rc::clone(&connection);

    let read_connections = Rc::clone(connections);

    let read_handle = handle.clone();

    let io_token = handle.insert_source(
        Generic::new(fd, Interest::READ, Mode::Level),
        move |_, _, state| {
            if !read_connections.borrow().active.contains_key(&id) {
                return Ok(PostAction::Remove);
            }

            let mut connection = read_connection.borrow_mut();

            if let Err(error) = connection.read_request(state) {
                eprintln!("IPC read error: {error}");

                finish_connection(&read_handle, &read_connections, id);

                return Ok(PostAction::Remove);
            }

            match connection.status() {
                ConnectionStatus::ReadingHeader | ConnectionStatus::ReadingPayload => {
                    Ok(PostAction::Continue)
                }

                ConnectionStatus::Finished => {
                    finish_connection(&read_handle, &read_connections, id);

                    Ok(PostAction::Remove)
                }

                ConnectionStatus::Writing => {
                    if let Err(error) = connection.write_response() {
                        eprintln!("IPC write error: {error}");

                        finish_connection(&read_handle, &read_connections, id);

                        return Ok(PostAction::Remove);
                    }

                    if connection.status() == ConnectionStatus::Finished {
                        if connection.stop_requested() {
                            state.running = false;
                        }

                        finish_connection(&read_handle, &read_connections, id);

                        return Ok(PostAction::Remove);
                    }

                    // The response is not fully written.
                    // Switch to a WRITE event source.

                    drop(connection);

                    let result = register_write_source(
                        &read_handle,
                        Rc::clone(&read_connection),
                        &read_connections,
                        id,
                    );

                    if let Err(error) = result {
                        eprintln!(
                            "IPC write registration error: \
                             {error}"
                        );

                        finish_connection(&read_handle, &read_connections, id);
                    }

                    Ok(PostAction::Remove)
                }
            }
        },
    )?;

    let timeout_handle = handle.clone();

    let timeout_connections = Rc::clone(connections);

    let timer = handle.insert_source(
        Timer::from_duration(CONNECTION_TIMEOUT),
        move |_, _, _state| {
            let tokens = timeout_connections.borrow_mut().active.remove(&id);

            if let Some(tokens) = tokens {
                eprintln!("IPC connection timed out");

                timeout_handle.remove(tokens.io);
            }

            TimeoutAction::Drop
        },
    );

    let timer_token = match timer {
        Ok(token) => token,

        Err(error) => {
            handle.remove(io_token);

            return Err(error.into());
        }
    };

    connections.borrow_mut().active.insert(
        id,
        ConnectionTokens {
            io: io_token,

            timer: timer_token,
        },
    );

    Ok(())
}

fn register_write_source(
    handle: &LoopHandle<'static, AppState>,
    connection: Rc<RefCell<IpcConnection>>,
    connections: &SharedConnections,
    id: ConnectionId,
) -> AppResult<()> {
    let fd = connection.borrow().as_fd().try_clone_to_owned()?;

    let write_handle = handle.clone();

    let write_connections = Rc::clone(connections);

    let token = handle.insert_source(
        Generic::new(fd, Interest::WRITE, Mode::Level),
        move |_, _, state| {
            if !write_connections.borrow().active.contains_key(&id) {
                return Ok(PostAction::Remove);
            }

            let mut connection = connection.borrow_mut();

            if let Err(error) = connection.write_response() {
                eprintln!("IPC write error: {error}");

                finish_connection(&write_handle, &write_connections, id);

                return Ok(PostAction::Remove);
            }

            if connection.status() == ConnectionStatus::Finished {
                if connection.stop_requested() {
                    state.running = false;
                }

                finish_connection(&write_handle, &write_connections, id);

                Ok(PostAction::Remove)
            } else {
                Ok(PostAction::Continue)
            }
        },
    )?;

    let mut connections = connections.borrow_mut();

    if let Some(tokens) = connections.active.get_mut(&id) {
        tokens.io = token;
    } else {
        handle.remove(token);
    }

    Ok(())
}

fn finish_connection(
    handle: &LoopHandle<'static, AppState>,
    connections: &SharedConnections,
    id: ConnectionId,
) {
    let tokens = connections.borrow_mut().active.remove(&id);

    if let Some(tokens) = tokens {
        handle.remove(tokens.timer);
    }

    // The current I/O source removes itself
    // by returning PostAction::Remove.
}
