//! Windows raw-handle adapter.
use kinekino_core::platform::CloseFailure;
use std::fs::{File, OpenOptions};
use std::os::windows::io::{IntoRawHandle, OwnedHandle};

/// Moves `file` into raw ownership and closes exactly that original handle once.
pub fn close_original(file: File) -> Result<(), CloseFailure> {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    let raw = file.into_raw_handle();
    // SAFETY: `raw` was just moved out of a live File; nothing else owns or closes it.
    unsafe { CloseHandle(HANDLE(raw)) }.map_err(|error| CloseFailure {
        raw: raw as usize,
        code: error.code().0,
    })
}

/// Opens a write-only null sink (`NUL`).
pub fn open_null_sink() -> std::io::Result<File> {
    OpenOptions::new().write(true).open("NUL")
}

/// Converts a standard pipe reader into an owned `File`.
pub fn file_from_pipe_reader(reader: std::io::PipeReader) -> File {
    File::from(OwnedHandle::from(reader))
}

/// Converts a standard pipe writer into an owned `File`.
pub fn file_from_pipe_writer(writer: std::io::PipeWriter) -> File {
    File::from(OwnedHandle::from(writer))
}
