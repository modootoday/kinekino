//! package-win: builds and unpack-verifies a portable Windows ZIP archive plus SHA-256
//! checksum from the release binaries and `.github/scripts/package-payload.txt`
//! (ADR 20261109101726). Never installs onto the host, never signs, and never publishes.
mod sha256;
mod zip_writer;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use crate::package_check::{self, payload};

const DEFAULT_PAYLOAD: &str = ".github/scripts/package-payload.txt";
const DEFAULT_TARGET: &str = "x86_64-pc-windows-msvc";
const USAGE: &str = "usage: package-win [--target TRIPLE] --bin-dir DIR --out-dir DIR [--version V] [--payload FILE] [--check]";

pub fn run(args: &[String]) -> ExitCode {
    match parse(args).and_then(|o| build(&o)) {
        Ok(zip) => {
            println!("package-win: {}", zip.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("package-win: {e}");
            ExitCode::FAILURE
        }
    }
}

struct Opts {
    target: String,
    bin_dir: PathBuf,
    out_dir: PathBuf,
    version: Option<String>,
    payload: PathBuf,
    check: bool,
}

fn parse(args: &[String]) -> Result<Opts, String> {
    let mut target = DEFAULT_TARGET.to_owned();
    let (mut bin_dir, mut out_dir, mut version) = (None, None, None);
    let mut payload = PathBuf::from(DEFAULT_PAYLOAD);
    let mut check = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = || it.next().cloned().ok_or_else(|| USAGE.to_owned());
        match a.as_str() {
            "--target" => target = value()?,
            "--bin-dir" => bin_dir = Some(PathBuf::from(value()?)),
            "--out-dir" => out_dir = Some(PathBuf::from(value()?)),
            "--version" => version = Some(value()?),
            "--payload" => payload = PathBuf::from(value()?),
            "--check" => check = true,
            _ => return Err(USAGE.into()),
        }
    }
    if !target.contains("windows") {
        return Err(format!("unsupported Windows target: {target}"));
    }
    Ok(Opts {
        target,
        bin_dir: bin_dir.ok_or(USAGE)?,
        out_dir: out_dir.ok_or(USAGE)?,
        version,
        payload,
        check,
    })
}

fn build(o: &Opts) -> Result<PathBuf, String> {
    let root = crate::workspace::root()?;
    let payload_path = if o.payload.is_absolute() {
        o.payload.clone()
    } else {
        root.join(&o.payload)
    };
    let text = fs::read_to_string(&payload_path)
        .map_err(|e| format!("read {}: {e}", payload_path.display()))?;
    let entries = payload::parse(&text)?;
    let top = payload::top_folder(&o.target);

    let mut files = Vec::with_capacity(entries.len());
    for entry in &entries {
        let (src, rel_name) = match entry {
            payload::Entry::Bin(name) => {
                let exe = format!("{name}.exe");
                (o.bin_dir.join(&exe), exe)
            }
            payload::Entry::File(name) => (root.join(name), name.clone()),
        };
        let bytes = fs::read(&src).map_err(|e| format!("read {}: {e}", src.display()))?;
        files.push((format!("{top}/{rel_name}"), bytes));
    }

    fs::create_dir_all(&o.out_dir).map_err(|e| format!("create {}: {e}", o.out_dir.display()))?;
    let archive_name = match &o.version {
        Some(v) => format!("kinekino-{v}-{}.zip", o.target),
        None => format!("kinekino-{}.zip", o.target),
    };
    let zip_path = o.out_dir.join(&archive_name);
    zip_writer::write_stored_zip(&zip_path, &files)?;

    let zip_bytes = fs::read(&zip_path).map_err(|e| format!("read {}: {e}", zip_path.display()))?;
    let digest = sha256::hex_digest(&zip_bytes);
    let mut sha_path = zip_path.as_os_str().to_os_string();
    sha_path.push(".sha256");
    fs::write(
        PathBuf::from(sha_path),
        format!("{digest}  {archive_name}\n"),
    )
    .map_err(|e| format!("write .sha256: {e}"))?;

    if o.check {
        verify_archive(&zip_path, &entries, &o.target)?;
    }
    Ok(zip_path)
}

fn verify_archive(zip_path: &Path, entries: &[payload::Entry], target: &str) -> Result<(), String> {
    let want = payload::expected(entries, target);
    let got = package_check::archive::list(zip_path)?;
    let top = payload::top_folder(target);
    package_check::compare(&want, &got, &top)?;

    let work = std::env::temp_dir().join(format!(
        "kk-win-unpack-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let res = (|| -> Result<(), String> {
        let extracted = zip_writer::extract_stored_zip(zip_path, &work)?;
        if extracted.len() != want.len() {
            return Err(format!(
                "expected {} extracted files, got {}",
                want.len(),
                extracted.len()
            ));
        }
        for rel in &want {
            let p = work.join(rel);
            if !p.is_file() {
                return Err(format!("unpacked zip missing {rel}"));
            }
        }
        if std::env::consts::OS == "windows" {
            let cli = work.join(&top).join("kinekino.exe");
            let empty_plugins = work.join("empty-plugins");
            fs::create_dir_all(&empty_plugins).map_err(|e| format!("mkdir empty-plugins: {e}"))?;
            let out = Command::new(&cli)
                .args(["plugins", "list"])
                .env("KINEKINO_PLUGIN_DIR", &empty_plugins)
                .output()
                .map_err(|e| format!("run unpacked kinekino.exe: {e}"))?;
            if !out.status.success() {
                return Err(format!(
                    "unpacked kinekino.exe plugins list failed: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                ));
            }
        }
        Ok(())
    })();
    let _ = fs::remove_dir_all(&work);
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_and_checks_portable_windows_zip_with_sha256() {
        let work = std::env::temp_dir().join(format!(
            "kk-pkgwin-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let bin_dir = work.join("bin");
        let out_dir = work.join("out");
        fs::create_dir_all(&bin_dir).unwrap();
        for name in ["kinekino.exe", "player.exe", "kinekino-vad-worker.exe"] {
            fs::write(bin_dir.join(name), format!("stub-{name}")).unwrap();
        }
        let opts = Opts {
            target: DEFAULT_TARGET.into(),
            bin_dir,
            out_dir: out_dir.clone(),
            version: Some("0.1.0-test".into()),
            payload: PathBuf::from(DEFAULT_PAYLOAD),
            check: false,
        };
        let zip = build(&opts).unwrap();
        assert!(zip.is_file());
        let sha_file = PathBuf::from(format!("{}.sha256", zip.display()));
        let sha_text = fs::read_to_string(&sha_file).unwrap();
        assert!(sha_text.contains("kinekino-0.1.0-test-x86_64-pc-windows-msvc.zip"));
        assert_eq!(sha_text.split_whitespace().next().unwrap().len(), 64);

        // Verify archive matches `package_check::archive::list` + `compare`.
        let root = crate::workspace::root().unwrap();
        let entries =
            payload::parse(&fs::read_to_string(root.join(DEFAULT_PAYLOAD)).unwrap()).unwrap();
        let want = payload::expected(&entries, DEFAULT_TARGET);
        let got = package_check::archive::list(&zip).unwrap();
        package_check::compare(&want, &got, &payload::top_folder(DEFAULT_TARGET)).unwrap();

        // Verify roundtrip extraction matches byte-for-byte.
        let unpack = work.join("unpack");
        let extracted = zip_writer::extract_stored_zip(&zip, &unpack).unwrap();
        assert_eq!(extracted.len(), want.len());
        assert_eq!(
            fs::read_to_string(unpack.join("kinekino-x86_64-pc-windows-msvc/kinekino.exe"))
                .unwrap(),
            "stub-kinekino.exe"
        );

        let _ = fs::remove_dir_all(&work);
    }
}
