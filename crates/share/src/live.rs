//! The launcher's live session: a file the launcher opened from Nextcloud.
//!
//! The launcher opens a Nextcloud file as a local working copy under its own folder, which no
//! desktop-client sync folder covers, so [`crate::desktop_route`] finds nothing for it. The
//! launcher writes a live-session JSON file next to the copy; its `server`, `fileId` and `path`
//! (the file's path in the user's files, from `/`) are enough for Share to open the file's own
//! sharing ([`crate::file_sharing_url`]).
//!
//! Only those three fields are deserialized. The session's other fields (the ticket and the assist
//! token among them) are skipped by the parser and never kept.

use std::path::Path;

use serde::Deserialize;

use crate::ShareRoute;

/// The largest live-session file [`live_route`] reads. A real one is well under a kilobyte.
pub const MAX_SESSION_BYTES: u64 = 1 << 20;

/// The fields Share needs; everything else in the session is ignored.
#[derive(Deserialize)]
struct Session {
    server: String,
    #[serde(rename = "fileId")]
    file_id: u64,
    path: String,
}

/// The route for the file a live session describes, read from the launcher's session file.
/// `None` when the file is missing, not a regular file, over [`MAX_SESSION_BYTES`], or not a
/// usable session ([`live_route_from_json`]).
pub fn live_route(session_file: &Path) -> Option<ShareRoute> {
    if cfg!(target_arch = "wasm32") {
        return None;
    }
    let meta = std::fs::metadata(session_file).ok()?;
    if !meta.is_file() || meta.len() > MAX_SESSION_BYTES {
        return None;
    }
    live_route_from_json(&std::fs::read_to_string(session_file).ok()?)
}

/// The route for a live-session JSON text: [`ShareRoute::NextcloudFile`] when `server` is an
/// `https` URL (or `http` on `localhost`, `127.0.0.1` or `[::1]`), `fileId` is an integer above 0
/// and `path` names a file; `None` otherwise.
pub fn live_route_from_json(json: &str) -> Option<ShareRoute> {
    let session: Session = serde_json::from_str(json).ok()?;
    if session.file_id == 0 || !session.path.split('/').any(|n| !n.is_empty()) || !server_allowed(&session.server) {
        return None;
    }
    Some(ShareRoute::NextcloudFile { server: session.server, file_id: session.file_id, remote_path: session.path })
}

/// `https://<host>…`, or `http://` to a loopback host. No user info, no whitespace or controls.
fn server_allowed(server: &str) -> bool {
    if server.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    let Some((scheme, rest)) = server.split_once("://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.contains('@') {
        return false;
    }
    let host = if authority.starts_with('[') {
        match authority.find(']') {
            Some(end) => {
                let (host, port) = authority.split_at(end + 1);
                if !(port.is_empty() || port.starts_with(':')) {
                    return false;
                }
                host
            }
            None => return false,
        }
    } else {
        authority.split(':').next().unwrap_or_default()
    };
    if host.is_empty() {
        return false;
    }
    if scheme.eq_ignore_ascii_case("https") {
        return true;
    }
    scheme.eq_ignore_ascii_case("http") && ["localhost", "127.0.0.1", "[::1]"].iter().any(|h| host.eq_ignore_ascii_case(h))
}
