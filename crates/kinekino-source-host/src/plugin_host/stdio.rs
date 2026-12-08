//! OS-neutral stdio helpers for plugin worker spawn (pipes + null sink) via `OsPolicy`.
use std::fs::File;

pub(super) fn null_sink() -> std::io::Result<File> {
    kinekino_process::infrastructure::os_policy::open_null_sink()
}

pub(super) fn file_from_pipe_reader(reader: std::io::PipeReader) -> File {
    kinekino_process::infrastructure::os_policy::file_from_pipe_reader(reader)
}

pub(super) fn file_from_pipe_writer(writer: std::io::PipeWriter) -> File {
    kinekino_process::infrastructure::os_policy::file_from_pipe_writer(writer)
}
