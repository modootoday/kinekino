use super::*;
use serde_json::json;
use std::{fs, io::Read};
struct Control;
impl MutationControl for Control {
    fn checkpoint(&self) -> Result<(), ApiError> {
        Ok(())
    }
}
#[test]
#[ignore = "Actual Windows original-handle file lifetime; fresh evidence and fixed TMP, no GUI/models"]
fn original_delete_on_close_waits_for_readers_and_never_removes_foreign_names() {
    let evidence =
        PathBuf::from(std::env::var_os("CLIP_WORKING_EVIDENCE_DIR").expect("Fresh evidence"));
    fs::create_dir(&evidence).unwrap();
    let sentinel = evidence.join("original-sentinel.txt");
    fs::write(&sentinel, b"original evidence is preserved").unwrap();
    let root = std::env::temp_dir();
    let mut working = ClipWorkingFile::create(&root, 262144, &Control).unwrap();
    let bytes = b"new ephemeral clip working input";
    let facts = working.seal(bytes, &Control).unwrap();
    let path = working.path().to_path_buf();
    assert!(OpenOptions::new().write(true).open(&path).is_err());
    assert!(fs::rename(&path, path.with_extension("moved")).is_err());
    let mut reader = working.with_reader(Ok).unwrap();
    fs::write(
        evidence.join("input-facts.json"),
        serde_json::to_vec_pretty(&facts).unwrap(),
    )
    .unwrap();
    drop(working);
    let mut observed = Vec::new();
    reader.read_to_end(&mut observed).unwrap();
    assert_eq!(observed, bytes);
    drop(reader);
    assert!(!path.exists());
    fs::write(&path, b"later independently created file").unwrap();
    assert_eq!(
        fs::read(&path).unwrap(),
        b"later independently created file"
    );
    let mut partial = ClipWorkingFile::create(&root, 262144, &Control).unwrap();
    let partial_path = partial.path().to_path_buf();
    struct CancelAfterWrite(PathBuf);
    impl MutationControl for CancelAfterWrite {
        fn checkpoint(&self) -> Result<(), ApiError> {
            if fs::metadata(&self.0).is_ok_and(|m| m.len() > 0) {
                Err(ApiError::new(
                    ErrorCode::Cancelled,
                    "cancel after original partial write",
                ))
            } else {
                Ok(())
            }
        }
    }
    let primary = partial
        .seal(&vec![7; 131072], &CancelAfterWrite(partial_path.clone()))
        .unwrap_err();
    assert_eq!(primary.code, ErrorCode::Cancelled);
    let length = partial.inner().file.metadata().unwrap().len();
    assert!(length > 0 && length < 131072);
    assert_eq!(
        partial.seal(b"retry", &Control).unwrap_err().code,
        ErrorCode::RevisionConflict
    );
    drop(partial);
    assert!(!partial_path.exists());
    let mut bounded = ClipWorkingFile::create(&root, 8, &Control).unwrap();
    let bounded_path = bounded.path().to_path_buf();
    assert_eq!(
        bounded.seal(&[0; 9], &Control).unwrap_err().code,
        ErrorCode::ResourceExhausted
    );
    drop(bounded);
    assert!(!bounded_path.exists());
    assert_eq!(
        fs::read(&sentinel).unwrap(),
        b"original evidence is preserved"
    );
    fs::write(evidence.join("verification.json"),serde_json::to_vec_pretty(&json!({"original_file_write_and_rename_denied":true,"independent_read_cursor_verified":true,"readers_outlive_parent_close_without_losing_bytes":true,"deleted_after_last_reader_closed":true,"cancelled_partial_and_oversized_new_files_deleted":true,"foreign_replacement_path":path,"foreign_replacement_and_original_evidence_preserved":true,"cancelled_primary_error_preserved":true,"jobs_or_full_cleanup_verified":false})).unwrap()).unwrap();
}

#[test]
fn working_file_drop_and_release_clean_up_without_unlinking_foreign_file() {
    let dir = std::env::temp_dir().join(format!("kk-working-cleanup-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    // 1. Direct drop cleans up temporary file (and sealed bytes are readable via with_reader).
    let mut w1 = ClipWorkingFile::create(&dir, 4096, &Control).unwrap();
    let facts = w1.seal(b"drop cleanup bytes", &Control).unwrap();
    assert_eq!(facts.bytes, b"drop cleanup bytes".len() as u64);
    let read_back = w1
        .with_reader(|mut r| {
            let mut buf = Vec::new();
            r.read_to_end(&mut buf)
                .map_err(kinekino_core::file_publication::io_error)?;
            Ok(buf)
        })
        .unwrap();
    assert_eq!(read_back, b"drop cleanup bytes");
    let p1 = w1.path().to_path_buf();
    assert!(p1.is_file());
    drop(w1);
    assert!(!p1.exists(), "dropped working file leaked at {p1:?}");
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);

    // 2. into_release().poll() cleans up temporary file.
    let mut w2 = ClipWorkingFile::create(&dir, 4096, &Control).unwrap();
    w2.seal(b"release cleanup bytes", &Control).unwrap();
    let p2 = w2.path().to_path_buf();
    let mut rel = w2.into_release();
    assert!(rel.poll().unwrap());
    drop(rel);
    assert!(!p2.exists(), "released working file leaked at {p2:?}");
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);

    // 3. Foreign replacement at same path is NEVER unlinked.
    if !crate::infrastructure::os_policy::has_mandatory_share_modes() {
        let mut w3 = ClipWorkingFile::create(&dir, 4096, &Control).unwrap();
        w3.seal(b"original posix bytes", &Control).unwrap();
        let p3 = w3.path().to_path_buf();
        fs::remove_file(&p3).unwrap();
        fs::write(&p3, b"foreign posix replacement").unwrap();
        drop(w3);
        assert_eq!(fs::read(&p3).unwrap(), b"foreign posix replacement");
        fs::remove_file(&p3).unwrap();

        let mut w4 = ClipWorkingFile::create(&dir, 4096, &Control).unwrap();
        w4.seal(b"original posix release", &Control).unwrap();
        let p4 = w4.path().to_path_buf();
        fs::remove_file(&p4).unwrap();
        fs::write(&p4, b"foreign posix release replacement").unwrap();
        let mut rel4 = w4.into_release();
        assert!(rel4.poll().unwrap());
        drop(rel4);
        assert_eq!(fs::read(&p4).unwrap(), b"foreign posix release replacement");
        fs::remove_file(&p4).unwrap();
    } else {
        let mut w3 = ClipWorkingFile::create(&dir, 4096, &Control).unwrap();
        w3.seal(b"original win bytes", &Control).unwrap();
        let p3 = w3.path().to_path_buf();
        let mut rel3 = w3.into_release();
        assert!(rel3.poll().unwrap());
        fs::write(&p3, b"foreign win replacement").unwrap();
        assert!(rel3.poll().unwrap());
        drop(rel3);
        assert_eq!(fs::read(&p3).unwrap(), b"foreign win replacement");
        fs::remove_file(&p3).unwrap();
    }

    let _ = fs::remove_dir_all(&dir);
}
