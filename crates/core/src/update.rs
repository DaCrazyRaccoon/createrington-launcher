const APPIMAGE_SUFFIX: &str = ".AppImage";
const DEB_SUFFIX: &str = ".deb";

/// The address of the `.deb` published next to the AppImage an update names, for a launcher installed from a package that cannot replace itself. `None` when the address does not name an AppImage.
pub fn deb_next_to(appimage_url: &str) -> Option<String> {
    appimage_url
        .strip_suffix(APPIMAGE_SUFFIX)
        .map(|stem| format!("{stem}{DEB_SUFFIX}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_deb_is_named_like_the_appimage() {
        assert_eq!(
            deb_next_to(
                "https://gitea.matejhoz.com/api/packages/matejhozlar/generic/createrington-launcher/0.2.0/createrington-launcher_0.2.0_amd64.AppImage"
            )
            .as_deref(),
            Some(
                "https://gitea.matejhoz.com/api/packages/matejhozlar/generic/createrington-launcher/0.2.0/createrington-launcher_0.2.0_amd64.deb"
            )
        );
    }

    #[test]
    fn only_an_appimage_has_a_deb_next_to_it() {
        assert_eq!(
            deb_next_to("https://example.com/launcher_0.2.0_x64-setup.exe"),
            None
        );
        assert_eq!(deb_next_to("https://example.com/launcher.appimage"), None);
    }
}
