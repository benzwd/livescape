use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};
use gpui_component_assets::Assets as ComponentAssets;

/// Asset path of the Livescape logo used in the sidebar.
pub(crate) const LOGO: &str = "livescape/logo.svg";

const LOGO_SVG: &[u8] = include_bytes!("icons/logo.svg");

/// gpui-component icons plus the application's own assets.
pub(crate) struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == LOGO {
            return Ok(Some(Cow::Borrowed(LOGO_SVG)));
        }

        ComponentAssets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut assets = ComponentAssets.list(path)?;

        if LOGO.starts_with(path) {
            assets.push(LOGO.into());
        }

        Ok(assets)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logo_is_served() {
        let logo = Assets.load(LOGO).unwrap().unwrap();

        assert!(logo.starts_with(b"<svg"));
    }

    #[test]
    fn component_icons_are_still_served() {
        assert!(Assets.load("icons/settings.svg").unwrap().is_some());
    }
}
