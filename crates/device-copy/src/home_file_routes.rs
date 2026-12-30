//! Where home serves the files of the saved copy, and how large each may be.
//! The app and the web app get them with their own request.

use heem_core::ports::PortError;
use heem_protocol::clipboard::{CLIPBOARD_CONTENT_ROUTE, MAX_CLIPBOARD_CONTENT_BYTES};
use heem_protocol::figure_files::{FIGURE_PACKAGE_MAX_BYTES, figure_package_path};
use heem_protocol::wallpapers::WALLPAPER_PICTURE_MAX_BYTES;

/// The largest photo the server keeps: 2 MB.
const PERSON_PHOTO_MAX_BYTES: usize = 2 * 1024 * 1024;

/// One file on home's address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HomeFileRoute {
    /// The path, with a leading slash.
    pub path: String,
    /// A larger answer is refused.
    pub max_bytes: usize,
}

/// An id is a plain token: nothing that could change the path.
fn is_plain_token(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// The photo of a person. None: not an id, so there is no photo.
pub fn person_photo_route(person_id: &str) -> Option<HomeFileRoute> {
    is_plain_token(person_id).then(|| HomeFileRoute {
        path: format!("/people/{person_id}/photo"),
        max_bytes: PERSON_PHOTO_MAX_BYTES,
    })
}

/// A wallpaper picture. None: not an id, so there is no picture.
pub fn wallpaper_picture_route(picture_id: &str) -> Option<HomeFileRoute> {
    is_plain_token(picture_id).then(|| HomeFileRoute {
        path: format!("/wallpapers/pictures/{picture_id}"),
        max_bytes: WALLPAPER_PICTURE_MAX_BYTES,
    })
}

/// The zip of a figure package. None: not a hash, so there is no package.
pub fn figure_package_route(package_hash: &str) -> Option<HomeFileRoute> {
    is_plain_token(package_hash).then(|| HomeFileRoute {
        path: figure_package_path(package_hash),
        max_bytes: FIGURE_PACKAGE_MAX_BYTES,
    })
}

/// The bytes of a clipboard item.
pub fn clipboard_content_route(clipboard_item_id: &str) -> Result<HomeFileRoute, PortError> {
    if !is_plain_token(clipboard_item_id) {
        return Err(PortError::other("clipboard content: not an id"));
    }
    Ok(HomeFileRoute {
        path: CLIPBOARD_CONTENT_ROUTE.replace("{clipboard_item_id}", clipboard_item_id),
        max_bytes: usize::try_from(MAX_CLIPBOARD_CONTENT_BYTES).unwrap_or(usize::MAX),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_that_could_change_the_path_has_no_route() {
        for id in ["", "../people", "a/b", "a?b", "a%2fb"] {
            assert_eq!(person_photo_route(id), None);
            assert_eq!(wallpaper_picture_route(id), None);
            assert_eq!(figure_package_route(id), None);
            assert!(clipboard_content_route(id).is_err());
        }
        assert_eq!(
            figure_package_route("ab12").unwrap().path,
            "/figures/ab12.zip"
        );
        assert_eq!(person_photo_route("p-1").unwrap().path, "/people/p-1/photo");
        assert_eq!(
            clipboard_content_route("c_1").unwrap().path,
            "/clipboard/contents/c_1"
        );
    }
}
