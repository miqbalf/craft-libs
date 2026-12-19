//! The launcher's live session: the file-id sharing URL and which session files give a route.
//! Fake servers, ids and paths only; the token fields hold placeholder text.

use crate::{ShareAction, ShareRoute, file_sharing_url, live_route, live_route_from_json};

fn session(server: &str, file_id: &str, path: &str) -> String {
    format!(r#"{{"server":"{server}","fileId":{file_id},"path":"{path}","ticket":"placeholder-ticket","assistToken":"placeholder-assist"}}"#)
}

fn route(server: &str, file_id: &str, path: &str) -> Option<ShareRoute> {
    live_route_from_json(&session(server, file_id, path))
}

#[test]
fn the_file_sharing_url_opens_the_file_details_in_its_folder() {
    let root = file_sharing_url("https://cloud.example.org", 42, "/Report.docx");
    assert_eq!(root, "https://cloud.example.org/index.php/apps/files/files/42?dir=/&opendetails=true");
    let nested = file_sharing_url("https://cloud.example.org/nextcloud/", 7, "/Team/Q3/Report.docx");
    assert_eq!(nested, "https://cloud.example.org/nextcloud/index.php/apps/files/files/7?dir=/Team/Q3&opendetails=true");
}

#[test]
fn the_file_sharing_url_encodes_every_folder_name() {
    let url = file_sharing_url("https://cloud.example.org", 9, "/Ünï & co/a b/50%+#?=x/Report.docx");
    let dir = url.split("?dir=").nth(1).and_then(|q| q.strip_suffix("&opendetails=true")).unwrap_or_default();
    assert_eq!(dir, "/%C3%9Cn%C3%AF%20%26%20co/a%20b/50%25%2B%23%3F%3Dx");
    assert!(!url.contains("Report"), "the file name is not part of the folder: {url}");
    assert_eq!(url.matches('&').count(), 1, "only the opendetails separator is a raw `&`: {url}");
}

#[test]
fn a_trailing_slash_on_the_server_does_not_double() {
    assert_eq!(file_sharing_url("https://cloud.example.org///", 3, "/a.docx"), file_sharing_url("https://cloud.example.org", 3, "/a.docx"));
}

#[test]
fn a_live_session_on_https_routes_to_the_file() {
    let route = route("https://cloud.example.org/", "42", "/Folder/Report.docx").expect("route");
    assert_eq!(
        route,
        ShareRoute::NextcloudFile { server: "https://cloud.example.org/".into(), file_id: 42, remote_path: "/Folder/Report.docx".into() }
    );
    assert!(route.is_connected());
    assert_eq!(route.action(), ShareAction::OpenUrl(file_sharing_url("https://cloud.example.org", 42, "/Folder/Report.docx")));
}

#[test]
fn plain_http_is_taken_only_on_loopback() {
    for server in ["http://localhost:8080", "http://LOCALHOST", "http://127.0.0.1:8080/nc", "http://[::1]:8080", "HTTPS://cloud.example.org"] {
        assert!(route(server, "1", "/a.docx").is_some(), "{server}");
    }
    for server in [
        "http://cloud.example.org",
        "http://localhost.example.org",
        "http://127.0.0.1.example.org",
        "http://localhost@cloud.example.org",
        "http://[::1].example.org",
        "ftp://localhost",
        "https://",
        "https://user@cloud.example.org",
        "cloud.example.org",
        "",
    ] {
        assert!(route(server, "1", "/a.docx").is_none(), "{server}");
    }
}

#[test]
fn a_session_without_a_usable_file_id_or_path_has_no_route() {
    assert!(route("https://cloud.example.org", "0", "/a.docx").is_none());
    assert!(route("https://cloud.example.org", "-5", "/a.docx").is_none());
    assert!(route("https://cloud.example.org", "\"42\"", "/a.docx").is_none());
    assert!(route("https://cloud.example.org", "1.5", "/a.docx").is_none());
    assert!(route("https://cloud.example.org", "42", "").is_none());
    assert!(route("https://cloud.example.org", "42", "/").is_none());
    assert!(live_route_from_json(r#"{"server":"https://cloud.example.org","path":"/a.docx"}"#).is_none());
    assert!(live_route_from_json(r#"{"fileId":42,"path":"/a.docx"}"#).is_none());
    assert!(live_route_from_json("not json").is_none());
}

#[test]
fn a_session_file_is_read_from_disk_and_missing_or_huge_ones_give_none() {
    let dir = std::env::temp_dir().join(format!("craft-share-live-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let good = dir.join("session.json");
    std::fs::write(&good, session("https://cloud.example.org", "42", "/Folder/Report.docx")).expect("write");
    let big = dir.join("big.json");
    let padding = " ".repeat(2 << 20);
    std::fs::write(&big, format!("{padding}{}", session("https://cloud.example.org", "42", "/a.docx"))).expect("write");
    assert!(matches!(live_route(&good), Some(ShareRoute::NextcloudFile { file_id: 42, .. })));
    assert!(live_route(&dir.join("missing.json")).is_none());
    assert!(live_route(&big).is_none(), "an oversized session file is not read");
    assert!(live_route(&dir).is_none(), "a folder is not a session file");
    let _ = std::fs::remove_dir_all(&dir);
}
