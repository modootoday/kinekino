//! package-deb: builds and unpack-verifies a Linux `.deb` package from the release binaries
//! and `.github/scripts/package-payload.txt` (ADR 20261109101726, slice c).
//! Never installs onto the host, never signs, and never publishes.
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use crate::package_check::payload::{self, Entry};

const DEFAULT_PAYLOAD: &str = ".github/scripts/package-payload.txt";
const USAGE: &str = "usage: package-deb --target TRIPLE --bin-dir DIR --out-dir DIR [--version V] [--payload FILE] [--check]";

pub fn run(args: &[String]) -> ExitCode {
    match parse(args).and_then(|o| build(&o)) {
        Ok(deb) => {
            println!("package-deb: {}", deb.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("package-deb: {e}");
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
    let (mut target, mut bin_dir, mut out_dir, mut version) = (None, None, None, None);
    let mut payload = PathBuf::from(DEFAULT_PAYLOAD);
    let mut check = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = || it.next().cloned().ok_or_else(|| USAGE.to_owned());
        match a.as_str() {
            "--target" => target = Some(value()?),
            "--bin-dir" => bin_dir = Some(PathBuf::from(value()?)),
            "--out-dir" => out_dir = Some(PathBuf::from(value()?)),
            "--version" => version = Some(value()?),
            "--payload" => payload = PathBuf::from(value()?),
            "--check" => check = true,
            _ => return Err(USAGE.into()),
        }
    }
    Ok(Opts {
        target: target.ok_or(USAGE)?,
        bin_dir: bin_dir.ok_or(USAGE)?,
        out_dir: out_dir.ok_or(USAGE)?,
        version,
        payload,
        check,
    })
}

fn deb_arch(target: &str) -> Result<&'static str, String> {
    match target {
        "x86_64-unknown-linux-gnu" => Ok("amd64"),
        "aarch64-unknown-linux-gnu" => Ok("arm64"),
        other => Err(format!("unsupported .deb target: {other}")),
    }
}

fn read_workspace_version(root: &Path) -> Result<String, String> {
    let cargo =
        fs::read_to_string(root.join("Cargo.toml")).map_err(|e| format!("read Cargo.toml: {e}"))?;
    let mut in_pkg = false;
    for line in cargo.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            in_pkg = t == "[workspace.package]";
            continue;
        }
        if in_pkg && let Some(rest) = t.strip_prefix("version") {
            let rest = rest.trim().strip_prefix('=').unwrap_or("").trim();
            if let Some(v) = rest.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
                return Ok(v.to_owned());
            }
        }
    }
    Err("could not find [workspace.package] version in Cargo.toml".into())
}

fn control_file(version: &str, arch: &str) -> String {
    format!(
        "Package: kinekino\n\
         Version: {version}\n\
         Section: video\n\
         Priority: optional\n\
         Architecture: {arch}\n\
         Maintainer: modootoday <https://github.com/modootoday/kinekino>\n\
         Depends: libmpv2 (>= 0.38)\n\
         Recommends: mpv, ffmpeg\n\
         Description: Local-first desktop media player\n \
          kinekino is a local-first desktop media player and production CLI.\n"
    )
}

fn build(o: &Opts) -> Result<PathBuf, String> {
    let root = crate::workspace::root()?;
    let arch = deb_arch(&o.target)?;
    let version = match &o.version {
        Some(v) => v.clone(),
        None => read_workspace_version(&root)?,
    };
    let payload_path = if o.payload.is_absolute() {
        o.payload.clone()
    } else {
        root.join(&o.payload)
    };
    let text = fs::read_to_string(&payload_path)
        .map_err(|e| format!("read {}: {e}", payload_path.display()))?;
    let entries = payload::parse(&text)?;

    fs::create_dir_all(&o.out_dir).map_err(|e| format!("create {}: {e}", o.out_dir.display()))?;
    let work = std::env::temp_dir().join(format!(
        "kk-deb-{}-{}-{}",
        arch,
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let stage = work.join("stage");
    let result = (|| -> Result<PathBuf, String> {
        stage_layout(&root, &o.bin_dir, &stage, &entries, &version, arch)?;
        let deb_name = format!("kinekino_{version}_{arch}.deb");
        let deb_path = o.out_dir.join(&deb_name);
        run_cmd(
            Command::new("dpkg-deb")
                .args(["--build", "--root-owner-group"])
                .arg(&stage)
                .arg(&deb_path),
            "dpkg-deb --build",
        )?;
        write_sha256(&deb_path)?;
        if o.check {
            unpack_and_verify(&deb_path, &work.join("unpack"), &entries)?;
        }
        Ok(deb_path)
    })();
    let _ = fs::remove_dir_all(&work);
    result
}

fn stage_layout(
    repo_root: &Path,
    bin_dir: &Path,
    stage: &Path,
    entries: &[Entry],
    version: &str,
    arch: &str,
) -> Result<(), String> {
    let debian = stage.join("DEBIAN");
    let lib_dir = stage.join("usr/lib/kinekino");
    let usr_bin = stage.join("usr/bin");
    let doc_dir = stage.join("usr/share/doc/kinekino");
    for d in [&debian, &lib_dir, &usr_bin, &doc_dir] {
        fs::create_dir_all(d).map_err(|e| format!("mkdir {}: {e}", d.display()))?;
    }
    fs::write(debian.join("control"), control_file(version, arch))
        .map_err(|e| format!("write control: {e}"))?;
    for entry in entries {
        match entry {
            Entry::Bin(name) => {
                let src = bin_dir.join(name);
                let dst = lib_dir.join(name);
                fs::copy(&src, &dst)
                    .map_err(|e| format!("copy {} -> {}: {e}", src.display(), dst.display()))?;
                set_mode(&dst, 0o755)?;
            }
            Entry::File(name) => {
                let src = repo_root.join(name);
                let dst = doc_dir.join(name);
                fs::copy(&src, &dst)
                    .map_err(|e| format!("copy {} -> {}: {e}", src.display(), dst.display()))?;
                set_mode(&dst, 0o644)?;
            }
        }
    }
    run_cmd(
        Command::new("ln")
            .args(["-s", "../lib/kinekino/kinekino"])
            .arg(usr_bin.join("kinekino")),
        "ln -s /usr/bin/kinekino",
    )?;
    Ok(())
}

fn unpack_and_verify(deb: &Path, unpack_dir: &Path, entries: &[Entry]) -> Result<(), String> {
    fs::create_dir_all(unpack_dir).map_err(|e| format!("mkdir {}: {e}", unpack_dir.display()))?;
    run_cmd(
        Command::new("dpkg-deb")
            .arg("--extract")
            .arg(deb)
            .arg(unpack_dir),
        "dpkg-deb --extract",
    )?;
    for entry in entries {
        let rel = match entry {
            Entry::Bin(name) => format!("usr/lib/kinekino/{name}"),
            Entry::File(name) => format!("usr/share/doc/kinekino/{name}"),
        };
        let path = unpack_dir.join(&rel);
        if !path.is_file() {
            return Err(format!("unpacked .deb missing {rel}"));
        }
    }
    let link = unpack_dir.join("usr/bin/kinekino");
    let target = fs::read_link(&link).map_err(|e| format!("readlink usr/bin/kinekino: {e}"))?;
    if target != Path::new("../lib/kinekino/kinekino") {
        return Err(format!(
            "unexpected /usr/bin/kinekino symlink target: {}",
            target.display()
        ));
    }
    let empty_plugins = unpack_dir.join("empty-plugins");
    fs::create_dir_all(&empty_plugins).map_err(|e| format!("mkdir empty-plugins: {e}"))?;
    run_cmd(
        Command::new(&link)
            .args(["plugins", "list"])
            .env("KINEKINO_PLUGIN_DIR", &empty_plugins),
        "unpacked kinekino plugins list",
    )?;
    Ok(())
}

fn write_sha256(deb: &Path) -> Result<(), String> {
    let parent = deb.parent().unwrap_or_else(|| Path::new("."));
    let file_name = deb
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("invalid deb filename")?;
    let out = Command::new("sha256sum")
        .arg(file_name)
        .current_dir(parent)
        .output()
        .map_err(|e| format!("run sha256sum: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "sha256sum failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let mut sha_path = deb.as_os_str().to_os_string();
    sha_path.push(".sha256");
    fs::write(PathBuf::from(sha_path), &out.stdout).map_err(|e| format!("write .sha256: {e}"))?;
    Ok(())
}

fn set_mode(path: &Path, mode: u32) -> Result<(), String> {
    run_cmd(
        Command::new("chmod").arg(format!("{mode:o}")).arg(path),
        "chmod",
    )
}

fn run_cmd(cmd: &mut Command, label: &str) -> Result<(), String> {
    let out = cmd.output().map_err(|e| format!("{label}: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "{label} failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_linux_targets_to_debian_architectures() {
        assert_eq!(deb_arch("x86_64-unknown-linux-gnu"), Ok("amd64"));
        assert_eq!(deb_arch("aarch64-unknown-linux-gnu"), Ok("arm64"));
        assert!(deb_arch("x86_64-pc-windows-msvc").is_err());
    }

    #[test]
    fn control_file_declares_libmpv_and_recommends() {
        let ctrl = control_file("0.1.0", "amd64");
        assert!(ctrl.contains("Depends: libmpv2 (>= 0.38)\n"));
        assert!(ctrl.contains("Recommends: mpv, ffmpeg\n"));
        assert!(ctrl.contains("Architecture: amd64\n"));
    }

    #[test]
    fn builds_and_unpack_verifies_deb_from_payload_list() {
        if Command::new("dpkg-deb").arg("--version").output().is_err() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("kk-deb-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let bin_dir = dir.join("bins");
        let out_dir = dir.join("out");
        fs::create_dir_all(&bin_dir).unwrap();
        let fake_cli = bin_dir.join("kinekino");
        fs::write(&fake_cli, "#!/bin/sh\necho '[]'\n").unwrap();
        set_mode(&fake_cli, 0o755).unwrap();
        for other in ["player", "kinekino-vad-worker"] {
            let p = bin_dir.join(other);
            fs::write(&p, b"bin").unwrap();
            set_mode(&p, 0o755).unwrap();
        }
        let opts = Opts {
            target: "x86_64-unknown-linux-gnu".into(),
            bin_dir,
            out_dir: out_dir.clone(),
            version: Some("0.1.0".into()),
            payload: PathBuf::from(DEFAULT_PAYLOAD),
            check: true,
        };
        let deb = build(&opts).unwrap();
        assert!(deb.is_file());
        assert!(out_dir.join("kinekino_0.1.0_amd64.deb.sha256").is_file());
        let _ = fs::remove_dir_all(&dir);
    }
}
