//! `kinekino watch [<file>] [--smoke] [--capture <file.png>]` (plan P6): the Meari player
//! window with libmpv frames. Same command on Linux and Windows; `--smoke` closes after
//! the first frames (with `--capture`, after writing a PNG of the window).
pub mod studio;

use crate::args::Args;
use kinekino_core::playback::{
    FilePlayerPrefsStore, FileResumeStore, FileSkipRangeStore, default_player_prefs_file,
    default_resume_file, default_skip_ranges_file,
};
use kinekino_libmpv::LibMpvSurface;
use kinekino_player_ui::{Controller, Options, RendererChoice};
use serde_json::json;
use std::path::PathBuf;
use studio::{StudioBridge, StudioRoots};

fn usage(message: &str) -> (u8, String) {
    (
        2,
        json!({"error": message, "usage": "kinekino watch [<file>] [--smoke] [--capture <file.png>] [--renderer cpu|gpu|gpu-allow-software] [--width <px>] [--height <px>]"})
            .to_string(),
    )
}

fn parse_dim(flag: &str, value: Option<&str>) -> Result<u32, (u8, String)> {
    let raw = value.ok_or_else(|| usage(&format!("{flag} needs a pixel integer")))?;
    let n: u32 = raw
        .parse()
        .map_err(|_| usage(&format!("{flag} must be a positive integer (1..=8192)")))?;
    if n == 0 || n > 8192 {
        return Err(usage(&format!("{flag} must be between 1 and 8192")));
    }
    Ok(n)
}

fn parse_args(
    args: &Args,
    env: &crate::Env,
) -> Result<(Options, StudioRoots, Option<PathBuf>), (u8, String)> {
    let mut options = Options::default();
    let mut roots = StudioRoots::from_env(env);
    let mut media = None;
    let mut i = 1;
    while let Some(arg) = args.get(i) {
        match arg {
            "--smoke" => options.smoke = true,
            "--capture" => {
                i += 1;
                match args.get(i) {
                    Some(p) => options.capture = Some(PathBuf::from(p)),
                    None => return Err(usage("--capture needs a .png path")),
                }
            }
            "--renderer" => {
                i += 1;
                match args.get(i).map(RendererChoice::parse) {
                    Some(Ok(choice)) => options.renderer = choice,
                    Some(Err(msg)) => return Err(usage(&msg)),
                    None => return Err(usage("--renderer needs cpu, gpu, or gpu-allow-software")),
                }
            }
            "--width" => {
                i += 1;
                options.width = Some(parse_dim("--width", args.get(i))?);
            }
            "--height" => {
                i += 1;
                options.height = Some(parse_dim("--height", args.get(i))?);
            }
            "--model-root"
            | "--job-root"
            | "--project-root"
            | "--proposal-root"
            | "--clip-project-root"
            | "--card-project-root"
            | "--asset-project-root" => {
                i += 1;
                let Some(p) = args.get(i).map(PathBuf::from) else {
                    return Err(usage(&format!("{arg} needs a directory path")));
                };
                match arg {
                    "--model-root" => roots.model_root = Some(p),
                    "--job-root" => roots.job_root = Some(p),
                    "--project-root" => roots.project_root = Some(p),
                    "--proposal-root" => roots.proposal_root = Some(p),
                    "--clip-project-root" => roots.clip_project_root = Some(p),
                    "--card-project-root" => roots.card_project_root = Some(p),
                    "--asset-project-root" => roots.asset_project_root = Some(p),
                    _ => {}
                }
            }
            "--asset-build-config" => {
                i += 1;
                let Some(p) = args.get(i).map(PathBuf::from) else {
                    return Err(usage("--asset-build-config needs a file path"));
                };
                roots.asset_build_config = Some(p);
            }
            "--asset-build-config-sha256" => {
                i += 1;
                let Some(sha) = args.get(i) else {
                    return Err(usage(
                        "--asset-build-config-sha256 needs a sha256 hex digest",
                    ));
                };
                roots.asset_build_config_sha256 = Some(sha.to_owned());
            }
            "--mock-inference" => roots.mock_inference = true,
            "--job-endpoint" => {
                i += 1;
                let Some(ep) = args.get(i) else {
                    return Err(usage("--job-endpoint needs an endpoint id"));
                };
                roots.job_endpoint = Some(ep.to_owned());
            }
            m if media.is_none() && !m.starts_with('-') => media = Some(PathBuf::from(m)),
            other => return Err(usage(&format!("watch: unexpected {other:?}"))),
        }
        i += 1;
    }
    if options.capture.is_some() && !options.smoke {
        return Err(usage("--capture needs --smoke"));
    }
    if let Some(m) = &media
        && !m.is_file()
    {
        return Err(usage(&format!("watch: no such file {}", m.display())));
    }
    Ok((options, roots, media))
}

pub fn run(args: &Args, env: &crate::Env) -> (u8, String) {
    let (mut options, roots, media) = match parse_args(args, env) {
        Ok(parsed) => parsed,
        Err(err) => return err,
    };
    // Audio stays on for real viewing; smoke runs are silent.
    let engine = match LibMpvSurface::new(None, options.smoke) {
        Ok(e) => e,
        Err(e) => {
            return (
                1,
                json!({"error": e.message, "needs": "libmpv"}).to_string(),
            );
        }
    };
    let mut controller = Controller::new(engine)
        .with_catalog(Box::new(crate::plugins::PluginCatalog::discover(env)));
    // A smoke run must not change the user's saved positions or prefs.
    let resume_file = default_resume_file(|k| env.get(k).map(str::to_owned));
    if let Some(path) = resume_file.filter(|_| !options.smoke) {
        controller = controller.with_resume(Box::new(FileResumeStore::at(path)));
    }
    let skip_file = default_skip_ranges_file(|k| env.get(k).map(str::to_owned));
    if let Some(path) = skip_file.filter(|_| !options.smoke) {
        controller = controller.with_skip_store(Box::new(FileSkipRangeStore::at(path)));
    }
    let prefs_file = default_player_prefs_file(|k| env.get(k).map(str::to_owned));
    if let Some(path) = prefs_file.filter(|_| !options.smoke) {
        controller = controller.with_prefs(Box::new(FilePlayerPrefsStore::at(path)));
    }
    let controller = controller.with_studio(Box::new(StudioBridge::new(roots)));
    options.expect_media = media.is_some();
    options.initial_media = media;
    match kinekino_player_ui::run(controller, options) {
        Ok(r) => (
            0,
            json!({
                "ok": true,
                "frames": r.frames,
                "uploads": r.uploads,
                "captured": r.captured,
                "remounts": r.remounts,
                "renderer": {
                    "requested": r.renderer.requested,
                    "actual": r.renderer.actual,
                    "software_fallback": r.renderer.software_fallback,
                    "adapter": r.renderer.adapter,
                }
            })
            .to_string(),
        ),
        Err(e) => (1, json!({"error": e}).to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watch_parses_width_and_height_and_rejects_invalid() {
        let env = crate::Env::from_pairs::<[(&str, &str); 0], _, _>([]);
        let (opts, _, _) = parse_args(
            &Args::new(["watch", "--width", "960", "--height", "540", "--smoke"]),
            &env,
        )
        .unwrap();
        assert_eq!((opts.width, opts.height), (Some(960), Some(540)));

        for bad in [
            vec!["watch", "--width", "0"],
            vec!["watch", "--height", "abc"],
            vec!["watch", "--width", "99999"],
            vec!["watch", "--width"],
            vec!["watch", "--height"],
        ] {
            let (code, _) = run(&Args::new(bad.clone()), &env);
            assert_eq!(code, 2, "expected usage exit 2 for {bad:?}");
        }
    }
}
