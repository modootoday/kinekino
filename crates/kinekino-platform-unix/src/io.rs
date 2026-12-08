//! Unix raw-descriptor adapter.
use kinekino_core::platform::CloseFailure;
use std::fs::{File, OpenOptions};
use std::os::fd::{IntoRawFd, OwnedFd};

/// Moves `file` into raw ownership and closes exactly that original descriptor once.
pub fn close_original(file: File) -> Result<(), CloseFailure> {
    let raw = file.into_raw_fd();
    // SAFETY: `raw` was just moved out of a live File; nothing else owns or closes it.
    if unsafe { libc::close(raw) } == 0 {
        Ok(())
    } else {
        Err(CloseFailure {
            raw: raw as usize,
            code: std::io::Error::last_os_error().raw_os_error().unwrap_or(-1),
        })
    }
}

/// Opens a write-only null sink (`/dev/null`).
pub fn open_null_sink() -> std::io::Result<File> {
    OpenOptions::new().write(true).open("/dev/null")
}

/// Converts a standard pipe reader into an owned `File`.
pub fn file_from_pipe_reader(reader: std::io::PipeReader) -> File {
    File::from(OwnedFd::from(reader))
}

/// Converts a standard pipe writer into an owned `File`.
pub fn file_from_pipe_writer(writer: std::io::PipeWriter) -> File {
    File::from(OwnedFd::from(writer))
}
