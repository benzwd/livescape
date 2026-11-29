use crate::ipc::protocol::DaemonStatus;

#[derive(Debug, Default)]
pub(crate) enum ConnectionState {
    #[default]
    Connecting,

    Connected(DaemonStatus),

    Disconnected {
        error: String,
    },
}

impl ConnectionState {
    pub(crate) fn is_connected(&self) -> bool {
        matches!(self, Self::Connected(_))
    }

    pub(crate) fn status(&self) -> Option<&DaemonStatus> {
        match self {
            Self::Connected(status) => Some(status),
            _ => None,
        }
    }

    pub(crate) fn label(&self) -> &'static str {
        match self {
            Self::Connecting => "Connecting...",
            Self::Connected(_) => "Connected",
            Self::Disconnected { .. } => "Disconnected",
        }
    }

    pub(crate) fn error(&self) -> Option<&str> {
        match self {
            Self::Disconnected { error } => Some(error),
            _ => None,
        }
    }
}
