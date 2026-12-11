//! Regression inputs for the November 2026 URL/cookie dependency fixes.
//! These fixtures contain no wallet data and never create a webview.

#[test]
fn nested_blob_origins_do_not_recurse_on_a_small_worker_stack() {
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(|| {
            for depth in [1_500, 10_000] {
                let raw = format!("{}https://example.test/", "blob:".repeat(depth));
                let parsed = url::Url::parse(&raw).unwrap();
                assert!(matches!(parsed.origin(), url::Origin::Opaque(_)));
                assert_eq!(url::quirks::origin(&parsed), "null");
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn ordinary_web_and_blob_origins_keep_their_expected_identity() {
    for raw in [
        "https://example.test/path",
        "blob:https://example.test/public-id",
    ] {
        let parsed = url::Url::parse(raw).unwrap();
        assert_eq!(
            parsed.origin().ascii_serialization(),
            "https://example.test"
        );
    }
    for raw in [
        "blob:ws://example.test/public-id",
        "blob:blob:https://example.test/public-id",
    ] {
        assert!(matches!(
            url::Url::parse(raw).unwrap().origin(),
            url::Origin::Opaque(_)
        ));
    }
}

#[test]
fn webview_cookie_parser_preserves_attributes_and_expiry_removal() {
    let cookie = tauri::webview::cookie::Cookie::parse(
        "groot_test=synthetic; Path=/; Secure; HttpOnly; SameSite=Strict; Max-Age=60",
    )
    .unwrap();
    assert_eq!(cookie.name(), "groot_test");
    assert_eq!(cookie.value(), "synthetic");
    assert_eq!(cookie.path(), Some("/"));
    assert_eq!(cookie.secure(), Some(true));
    assert_eq!(cookie.http_only(), Some(true));
    assert_eq!(
        cookie.same_site(),
        Some(tauri::webview::cookie::SameSite::Strict)
    );
    let mut removal = cookie.into_owned();
    removal.make_removal();
    assert_eq!(removal.max_age().unwrap().whole_seconds(), 0);
}
