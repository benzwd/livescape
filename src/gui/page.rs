use gpui_component::IconName;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Page {
    #[default]
    Gallery,
    Personal,
    Discover,
    Outputs,
    Settings,
}

impl Page {
    pub(crate) const ALL: [Self; 5] = [
        Self::Gallery,
        Self::Personal,
        Self::Discover,
        Self::Outputs,
        Self::Settings,
    ];

    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Gallery => "Gallery",
            Self::Personal => "My wallpapers",
            Self::Discover => "Discover",
            Self::Outputs => "Displays",
            Self::Settings => "Settings",
        }
    }

    pub(crate) fn description(self) -> &'static str {
        match self {
            Self::Gallery => "Browse available wallpapers",
            Self::Personal => "Manage your imported wallpapers",
            Self::Discover => "Discover new wallpapers",
            Self::Outputs => "Manage your connected displays",
            Self::Settings => "Configure Livescape",
        }
    }

    pub(crate) fn icon(self) -> IconName {
        match self {
            Self::Gallery => IconName::LayoutDashboard,
            Self::Personal => IconName::Folder,
            Self::Discover => IconName::Globe,
            Self::Outputs => IconName::Frame,
            Self::Settings => IconName::Settings,
        }
    }
}
