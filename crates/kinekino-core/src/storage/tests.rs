use super::publication::NEXT;
use super::*;
use kinekino_media_contracts::errors::{ApiError, ErrorCode};
use std::{fs, sync::atomic::Ordering};

fn root() -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!(
        "publication-guard-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&path).unwrap();
    path
}

#[test]
fn guard_observes_complete_temp_bytes_and_cancellation_leaves_no_publication() {
    let root = root();
    let target = root.join("output.json");
    let error = publish_guarded(target.to_str().unwrap(), b"complete bytes", || {
        assert!(!target.exists());
        let temp = fs::read_dir(&root).unwrap().next().unwrap().unwrap().path();
        assert_eq!(fs::read(temp).unwrap(), b"complete bytes");
        Err(ApiError::new(ErrorCode::Cancelled, "cancelled"))
    })
    .unwrap_err();
    assert_eq!(error.code, ErrorCode::Cancelled);
    assert!(!target.exists());
    assert_eq!(fs::read_dir(&root).unwrap().count(), 0);
    publish(target.to_str().unwrap(), b"retry").unwrap();
    assert_eq!(fs::read(&target).unwrap(), b"retry");
    let expired = root.join("expired.json");
    assert_eq!(
        publish_before(
            expired.to_str().unwrap(),
            b"late",
            Some(std::time::Instant::now())
        )
        .unwrap_err()
        .code,
        ErrorCode::Timeout
    );
    assert!(!expired.exists());
    assert_eq!(
        publish(target.to_str().unwrap(), b"replace")
            .unwrap_err()
            .code,
        ErrorCode::RevisionConflict
    );
    assert_eq!(fs::read(&target).unwrap(), b"retry");
}
