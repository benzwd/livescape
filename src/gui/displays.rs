use gpui::{Context, Div, div, img, prelude::*, px, rgb};

use gpui_component::{
    ActiveTheme, Icon, IconName, StyledExt,
    button::{Button, ButtonVariants},
};

use crate::{ipc::protocol::OutputStatus, library::Library, loading::LoadingStatus};

use super::{app::RustwallApp, connection::ConnectionState};
