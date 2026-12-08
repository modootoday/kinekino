//! ADR 0011 M3: discover a fake plugin, list it, and browse through the process boundary.
use kinekino_app::{Args, Env, run_plugins};
use kinekino_core::source::{SourceError, SourceProvider, SourceRef};
use kinekino_source_host::plugin_host::ProcessSource;
use std::sync::{Mutex, MutexGuard};

/// Tests run one at a time so a copy of the fixture executable is never inherited, still open
/// for writing, by a worker another test is forking ("Text file busy" on spawn).
static SERIAL: Mutex<()> = Mutex::new(());

fn setup(tag: &str) -> (MutexGuard<'static, ()>, std::path::PathBuf, Env) {
    let serial = SERIAL
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    kinekino_platform::install();
    let root = std::env::temp_dir().join(format!("kinekino-plugins-{tag}-{}", std::process::id()));
    let dir = root.join("fixture");
    std::fs::create_dir_all(&dir).unwrap();
    let exe = env!("CARGO_BIN_EXE_fake-source-plugin");
    let target = dir.join(format!("plugin{}", std::env::consts::EXE_SUFFIX));
    std::fs::copy(exe, &target).unwrap();
    let manifest = serde_json::json!({
        "id": "com.example.fixture", "version": "0.1.0", "api": "source/1",
        "capabilities": ["browse", "resolve"], "media_hosts": ["media.example.test"],
        "executable": target.file_name().unwrap().to_str().unwrap(),
    });
    std::fs::write(dir.join("plugin.json"), manifest.to_string()).unwrap();
    std::fs::create_dir_all(root.join("broken")).unwrap();
    std::fs::write(root.join("broken/plugin.json"), "{").unwrap();
    let env = Env::from_pairs([("KINEKINO_PLUGIN_DIR", root.to_str().unwrap())]);
    (serial, root, env)
}

#[test]
fn list_browse_and_capability_gate_over_process() {
    let (_serial, root, env) = setup("list");
    let (code, out) = run_plugins(&Args::new(["plugins", "list"]), &env);
    assert_eq!(code, 0);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["plugins"][0]["id"], "com.example.fixture");
    assert_eq!(v["plugins"][0]["media_hosts"][0], "media.example.test");
    assert_eq!(v["plugins"][0]["unsandboxed_granted"], false);
    assert!(
        matches!(
            v["plugins"][0]["sandbox"].as_str(),
            Some("enforced" | "unavailable")
        ),
        "{v}"
    );
    assert!(v["sandbox_capabilities"]["file_access"].is_string(), "{v}");
    assert_eq!(v["rejected"].as_array().unwrap().len(), 1);

    let granted_env = Env::from_pairs([
        ("KINEKINO_PLUGIN_DIR", root.to_str().unwrap()),
        ("KINEKINO_ALLOW_UNSANDBOXED_PLUGINS", "com.example.fixture"),
    ]);
    let (code_g, out_g) = run_plugins(&Args::new(["plugins", "list"]), &granted_env);
    assert_eq!(code_g, 0);
    let vg: serde_json::Value = serde_json::from_str(&out_g).unwrap();
    assert_eq!(vg["plugins"][0]["sandbox"], "unsandboxed_granted");
    assert_eq!(vg["plugins"][0]["unsandboxed_granted"], true);

    let plugin = kinekino_app::plugins::discovered(&env).remove(0);
    let source = ProcessSource::new(plugin);
    let cat = SourceRef {
        provider: "com.example.fixture".into(),
        id: "airing".into(),
    };
    let page = source.browse(&cat, 3).unwrap();
    assert_eq!(page.items[0].reference.id, "airing-3");
    assert_eq!(page.next_page, Some(4));
    assert!(matches!(
        source.search("x", 1),
        Err(SourceError::Unsupported(_))
    ));
    // Declared but the fixture refuses: error kind crosses the boundary.
    assert!(matches!(
        source.resolve(&cat),
        Err(SourceError::Unsupported(_))
    ));
    std::fs::remove_dir_all(root).ok();
}

/// 작품 탐색: the player's catalog lists the fake plugin and pages its root over the process.
#[test]
fn player_catalog_browses_the_fake_plugin() {
    use kinekino_player_ui::Catalog;
    let (_serial, root, env) = setup("catalog");
    let catalog = kinekino_app::plugins::PluginCatalog::discover(&env);
    let sources = catalog.sources();
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].title, "com.example.fixture");
    let page = catalog.browse(&sources[0].reference, 1).unwrap();
    assert_eq!(page.items[0].title, "Fixture  page 1");
    assert_eq!(page.next_page, Some(2));
    let other = SourceRef {
        provider: "com.example.missing".into(),
        id: String::new(),
    };
    assert_eq!(catalog.browse(&other, 1), Err(SourceError::NotFound));
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn player_catalog_thumbnail_enforces_media_hosts_and_decodes_loopback_png() {
    use kinekino_player_ui::Catalog;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    let (_serial, root, env) = setup("thumb");
    let dir = root.join("fixture");
    let exe = dir.join(format!("plugin{}", std::env::consts::EXE_SUFFIX));
    let manifest = serde_json::json!({
        "id": "com.example.fixture", "version": "0.1.0", "api": "source/1",
        "capabilities": ["browse"], "media_hosts": ["127.0.0.1"],
        "executable": exe.file_name().unwrap().to_str().unwrap(),
    });
    std::fs::write(dir.join("plugin.json"), manifest.to_string()).unwrap();

    // Minimal valid 1x1 RGBA PNG.
    let png_bytes: &[u8] = &[
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6,
        0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 156, 99, 248, 255, 255, 255,
        127, 0, 9, 251, 3, 253, 42, 134, 227, 138, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
    ];
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let srv = std::thread::spawn(move || {
        for _ in 0..2 {
            let Ok((mut stream, _)) = listener.accept() else {
                break;
            };
            let mut buf = [0u8; 512];
            let n = stream.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            if req.contains("GET /redirect ") {
                let _ = stream.write_all(
                    b"HTTP/1.1 302 Found\r\nLocation: https://evil.example.test/x.png\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                );
            } else {
                let hdr = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    png_bytes.len()
                );
                let _ = stream.write_all(hdr.as_bytes());
                let _ = stream.write_all(png_bytes);
            }
        }
    });

    let catalog = kinekino_app::plugins::PluginCatalog::discover(&env);
    let img = catalog
        .thumbnail("com.example.fixture", &format!("http://{addr}/ok.png"))
        .unwrap();
    assert_eq!((img.width, img.height, img.rgba.len()), (1, 1, 4));
    assert!(
        catalog
            .thumbnail("com.example.fixture", &format!("http://{addr}/redirect"))
            .is_err()
    );
    assert!(
        catalog
            .thumbnail("com.example.fixture", "https://evil.example.test/x.png")
            .is_err()
    );
    assert_eq!(
        catalog.thumbnail("com.example.missing", "https://127.0.0.1/x.png"),
        Err(SourceError::NotFound)
    );
    let _ = srv.join();
    std::fs::remove_dir_all(root).ok();
}
