use super::*;
use std::path::Path;

#[test]
fn manifest_rejects_escaping_executable_and_unknown_capability() {
    let dir = Path::new("/p");
    let ok = r#"{"id":"com.example.fixture","version":"1","api":"source/1","capabilities":["browse"],"executable":"bin/plugin"}"#;
    let m = PluginManifest::parse(dir, ok).unwrap();
    assert_eq!(m.executable, dir.join("bin/plugin"));
    assert!(PluginManifest::parse(dir, &ok.replace("bin/plugin", "../x")).is_err());
    assert!(PluginManifest::parse(dir, &ok.replace("browse", "teleport")).is_err());
}

#[test]
fn fixture_serves_browse_and_rejects_others() {
    let reply = wire::serve_fixture(
        r#"{"method":"browse","category":{"provider":"p","id":"airing"},"page":2}"#,
        "p",
    );
    assert!(reply.contains("airing-2"), "{reply}");
    assert!(
        wire::serve_fixture(r#"{"method":"search","query":"x","page":1}"#, "p")
            .contains("unsupported")
    );
}

/// Host side of the SDK golden contract: the same files the SDK tests read.
mod golden {
    use super::*;
    use kinekino_core::source::SourceCapability;
    use kinekino_plugin_sdk::golden::{self, lines};

    #[test]
    fn host_parses_golden_manifest_into_core_values() {
        let m = PluginManifest::parse(Path::new("/p"), golden::MANIFEST).unwrap();
        assert_eq!(m.source.id, "com.example.fixture");
        assert_eq!(m.source.capabilities.len(), 5);
        assert_eq!(m.source.capabilities[0], SourceCapability::Browse);
        assert_eq!(m.executable, Path::new("/p").join("bin/fixture-source"));
        assert_eq!(m.document.unwrap().kinds["watch"], "episode");
    }

    #[test]
    fn host_wire_reads_every_golden_line() {
        for l in lines(golden::SOURCE_REQUESTS) {
            serde_json::from_str::<wire::Request>(l).unwrap();
        }
        for l in lines(golden::SOURCE_RESPONSES) {
            serde_json::from_str::<wire::Response>(l).unwrap();
        }
        for l in lines(golden::DOCUMENT_REQUESTS) {
            let r: document_wire::DocRequest = serde_json::from_str(l).unwrap();
            let mut v = serde_json::to_value(r).unwrap();
            v[document_wire::PROTOCOL_FIELD] = document_wire::DOCUMENT_PROTOCOL.into();
            assert_eq!(v, serde_json::from_str::<serde_json::Value>(l).unwrap());
        }
        for l in lines(golden::DOCUMENT_RESPONSES) {
            serde_json::from_str::<document_wire::DocResponse>(l).unwrap();
        }
    }

    #[test]
    fn fixture_plugin_answers_golden_browse() {
        let first = lines(golden::SOURCE_REQUESTS).next().unwrap();
        let reply: wire::Response =
            serde_json::from_str(&wire::serve_fixture(first, "com.example.fixture")).unwrap();
        assert!(matches!(
            reply,
            wire::Response::Page {
                next_page: Some(2),
                ..
            }
        ));
    }
}

#[test]
fn page_thumbnail_enforces_media_hosts_and_https_or_loopback() {
    let manifest = PluginManifest::parse(
        Path::new("/p"),
        r#"{"id":"com.example.fixture","version":"1","api":"source/1","capabilities":["browse"],"media_hosts":["media.example.test","127.0.0.1"],"executable":"bin/plugin"}"#,
    )
    .unwrap();
    let items = vec![
        wire::Item {
            reference: wire::Ref {
                provider: "com.example.fixture".into(),
                id: "1".into(),
            },
            title: "ok https".into(),
            kind: None,
            thumbnail: Some("https://MEDIA.example.test/a.png".into()),
        },
        wire::Item {
            reference: wire::Ref {
                provider: "com.example.fixture".into(),
                id: "2".into(),
            },
            title: "ok loopback".into(),
            kind: None,
            thumbnail: Some("http://127.0.0.1:8080/b.png".into()),
        },
        wire::Item {
            reference: wire::Ref {
                provider: "com.example.fixture".into(),
                id: "3".into(),
            },
            title: "evil host".into(),
            kind: None,
            thumbnail: Some("https://evil.example.test/c.png".into()),
        },
        wire::Item {
            reference: wire::Ref {
                provider: "com.example.fixture".into(),
                id: "4".into(),
            },
            title: "plain http non-loopback".into(),
            kind: None,
            thumbnail: Some("http://media.example.test/d.png".into()),
        },
        wire::Item {
            reference: wire::Ref {
                provider: "com.example.fixture".into(),
                id: "5".into(),
            },
            title: "file scheme".into(),
            kind: None,
            thumbnail: Some("file:///etc/passwd".into()),
        },
        wire::Item {
            reference: wire::Ref {
                provider: "com.example.fixture".into(),
                id: "6".into(),
            },
            title: "js scheme".into(),
            kind: None,
            thumbnail: Some("javascript:alert(1)".into()),
        },
    ];
    let page = process::map_page(&manifest.source, items, None);
    assert_eq!(
        page.items[0].thumbnail.as_deref(),
        Some("https://MEDIA.example.test/a.png")
    );
    assert_eq!(
        page.items[1].thumbnail.as_deref(),
        Some("http://127.0.0.1:8080/b.png")
    );
    for idx in 2..6 {
        assert_eq!(
            page.items[idx].thumbnail, None,
            "item {idx} must be stripped"
        );
    }
}

#[test]
fn fetch_thumbnail_rejects_redirects_disallowed_hosts_and_bad_images_and_decodes_png() {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    let mut png_bytes = Vec::new();
    {
        let img = image::RgbaImage::from_pixel(2, 2, image::Rgba([255, 255, 255, 255]));
        img.write_to(
            &mut std::io::Cursor::new(&mut png_bytes),
            image::ImageFormat::Png,
        )
        .unwrap();
    }

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let body = png_bytes.clone();
    let srv = std::thread::spawn(move || {
        for _ in 0..3 {
            let Ok((mut stream, _)) = listener.accept() else {
                break;
            };
            let mut buf = [0u8; 1024];
            let n = stream.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            if req.contains("GET /redirect ") {
                let _ = stream.write_all(
                    b"HTTP/1.1 302 Found\r\nLocation: https://evil.example.test/x.png\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                );
            } else if req.contains("GET /bad ") {
                let _ = stream.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: 4\r\nConnection: close\r\n\r\nnoop",
                );
            } else {
                let hdr = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(hdr.as_bytes());
                let _ = stream.write_all(&body);
            }
        }
    });

    let manifest = PluginManifest::parse(
        Path::new("/p"),
        r#"{"id":"com.example.fixture","version":"1","api":"source/1","capabilities":["browse"],"media_hosts":["127.0.0.1"],"executable":"bin/plugin"}"#,
    )
    .unwrap();

    let img = process::fetch_thumbnail(&manifest.source, &format!("http://{addr}/ok.png")).unwrap();
    assert_eq!((img.width, img.height, img.rgba.len()), (2, 2, 16));
    assert!(
        process::fetch_thumbnail(&manifest.source, &format!("http://{addr}/redirect")).is_err()
    );
    assert!(process::fetch_thumbnail(&manifest.source, &format!("http://{addr}/bad")).is_err());
    assert!(
        process::fetch_thumbnail(&manifest.source, "https://evil.example.test/ok.png").is_err()
    );
    let _ = srv.join();
}

#[test]
fn backslash_spoof_and_userinfo_are_rejected_in_browse_resolve_and_thumbnail() {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    let mut png_bytes = Vec::new();
    {
        let img = image::RgbaImage::from_pixel(2, 2, image::Rgba([255, 255, 255, 255]));
        img.write_to(
            &mut std::io::Cursor::new(&mut png_bytes),
            image::ImageFormat::Png,
        )
        .unwrap();
    }

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let body = png_bytes.clone();
    let srv = std::thread::spawn(move || {
        // Accept any unexpected request if validation fails to block userinfo loopback.
        listener.set_nonblocking(true).ok();
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(500);
        while std::time::Instant::now() < deadline {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 512];
                let _ = stream.read(&mut buf);
                let hdr = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(hdr.as_bytes());
                let _ = stream.write_all(&body);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    });

    let manifest = PluginManifest::parse(
        Path::new("/p"),
        r#"{"id":"com.example.fixture","version":"1","api":"source/1","capabilities":["browse","resolve"],"media_hosts":["media.example.test","127.0.0.1"],"executable":"bin/plugin"}"#,
    )
    .unwrap();

    let bad_urls = [
        "https://evil.example.test\\@media.example.test/a.png".to_owned(),
        format!("http://evil.example.test\\@{addr}/ok.png"),
        "https://media.example.test\\@evil.example.test/a.png".to_owned(),
        format!("http://user:pass@{addr}/ok.png"),
        "https://user:pass@media.example.test/a.png".to_owned(),
        "https://@media.example.test/a.png".to_owned(),
    ];

    let items: Vec<wire::Item> = bad_urls
        .iter()
        .enumerate()
        .map(|(i, u)| wire::Item {
            reference: wire::Ref {
                provider: "com.example.fixture".into(),
                id: i.to_string(),
            },
            title: format!("bad {i}"),
            kind: None,
            thumbnail: Some(u.clone()),
        })
        .collect();
    let page = process::map_page(&manifest.source, items, None);
    for (idx, item) in page.items.iter().enumerate() {
        assert_eq!(
            item.thumbnail, None,
            "map_page must strip {}",
            bad_urls[idx]
        );
    }

    for u in &bad_urls {
        assert!(
            matches!(
                process::map_streams(
                    &manifest.source,
                    vec![wire::Stream {
                        url: u.clone(),
                        headers: Vec::new(),
                    }],
                ),
                Err(kinekino_core::source::SourceError::Invalid(_))
            ),
            "resolve(map_streams) must reject {u}"
        );
        assert!(
            matches!(
                process::fetch_thumbnail(&manifest.source, u),
                Err(kinekino_core::source::SourceError::Invalid(_))
            ),
            "fetch_thumbnail must reject {u}"
        );
    }
    assert!(
        process::map_streams(
            &manifest.source,
            vec![
                wire::Stream {
                    url: "https://media.example.test/stream.mp4".into(),
                    headers: Vec::new(),
                },
                wire::Stream {
                    url: format!("http://{addr}/stream.mp4"),
                    headers: Vec::new(),
                },
            ],
        )
        .is_ok()
    );
    let _ = srv.join();
}
