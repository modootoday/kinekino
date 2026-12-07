//! Shared fixed first-stream CPU capture command. No tool discovery or execution.
use crate::application::api::{ApiError, ErrorCode};
use std::{ffi::OsString, path::Path};
#[derive(Clone, Copy)]
pub(crate) enum Selection {
    FirstDecoded,
    AtOrAfter(u128),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct HdrToneMapPlan<'a> {
    pub transfer: &'a str,
    pub primaries: Option<&'a str>,
    pub color_space: Option<&'a str>,
}

fn hdr_filter_suffix(plan: HdrToneMapPlan<'_>) -> Result<String, ApiError> {
    let tin = match plan.transfer {
        "smpte2084" => "smpte2084",
        "arib-std-b67" => "arib-std-b67",
        _ => {
            return Err(ApiError::new(
                ErrorCode::Unsupported,
                "Unsupported HDR transfer for tone mapping",
            ));
        }
    };
    let pin = match plan.primaries {
        Some("bt2020") | None | Some("unknown") | Some("unspecified") | Some("") => "bt2020",
        Some("bt709") => "bt709",
        Some("smpte431") => "smpte431",
        Some("smpte432") => "smpte432",
        _ => {
            return Err(ApiError::new(
                ErrorCode::Unsupported,
                "Unsupported HDR color primaries for tone mapping",
            ));
        }
    };
    let min = match plan.color_space {
        Some("bt2020nc") | Some("bt2020_ncl") | None | Some("unknown") | Some("unspecified")
        | Some("") => "bt2020nc",
        Some("bt709") => "bt709",
        _ => {
            return Err(ApiError::new(
                ErrorCode::Unsupported,
                "Unsupported HDR color matrix for tone mapping",
            ));
        }
    };
    Ok(format!(
        "zscale=tin={tin}:pin={pin}:min={min}:p={pin}:t=linear:npl=100,format=gbrpf32le,zscale=p=bt709,tonemap=tonemap=hable:desat=0,zscale=t=bt709:m=bt709:r=tv,format=rgb24"
    ))
}

pub(crate) fn arguments(
    input: &Path,
    demuxer: &str,
    selection: Selection,
    seek: Option<&str>,
    threads: u8,
) -> Result<Vec<OsString>, ApiError> {
    arguments_with_hdr(input, demuxer, selection, seek, threads, None)
}

pub(crate) fn arguments_with_hdr(
    input: &Path,
    demuxer: &str,
    selection: Selection,
    seek: Option<&str>,
    threads: u8,
    hdr: Option<HdrToneMapPlan<'_>>,
) -> Result<Vec<OsString>, ApiError> {
    if !["mov", "matroska"].contains(&demuxer) || !(1..=2).contains(&threads) {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "Unsupported capture demuxer or thread budget",
        ));
    }
    let mut filter = match selection {
        Selection::FirstDecoded => "select=eq(n\\,0),showinfo".to_owned(),
        Selection::AtOrAfter(threshold) if threshold <= 1u128 << 53 => {
            format!("select=gte(pts\\,{threshold}),showinfo")
        }
        Selection::AtOrAfter(_) => {
            return Err(ApiError::new(
                ErrorCode::Unsupported,
                "Capture threshold exceeds exact FFmpeg expression integer range",
            ));
        }
    };
    if let Some(hdr_plan) = hdr {
        filter.push(',');
        filter.push_str(&hdr_filter_suffix(hdr_plan)?);
    }
    let count = threads.to_string();
    let mut arguments: Vec<OsString> = [
        "-hide_banner",
        "-nostdin",
        "-loglevel",
        "info",
        "-filter_threads",
        "1",
        "-max_alloc",
        "268435456",
        "-threads",
        &count,
        "-copyts",
        "-noautorotate",
        "-protocol_whitelist",
        "file",
        "-f",
        demuxer,
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    if demuxer == "mov" {
        arguments.extend(["-enable_drefs", "0"].into_iter().map(OsString::from));
    }
    if let Some(timestamp) = seek {
        arguments.extend(
            ["-seek_timestamp", "1", "-noaccurate_seek", "-ss", timestamp]
                .into_iter()
                .map(OsString::from),
        );
    }
    arguments.push("-i".into());
    arguments.push(input.as_os_str().to_owned());
    arguments.extend(
        [
            "-map",
            "0:v:0",
            "-an",
            "-sn",
            "-dn",
            "-vf",
            &filter,
            "-frames:v",
            "1",
            "-fps_mode",
            "passthrough",
            "-c:v",
            "png",
            "-pix_fmt",
            "rgb24",
            "-threads",
            &count,
            "-f",
            "image2pipe",
            "pipe:1",
        ]
        .into_iter()
        .map(OsString::from),
    );
    Ok(arguments)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn first_frame_and_exact_integer_threshold_share_fixed_source_output_contract() {
        let source = Path::new("C:/private/source.mp4");
        let origin = arguments(source, "mov", Selection::FirstDecoded, None, 1).unwrap();
        assert!(origin.contains(&OsString::from("select=eq(n\\,0),showinfo")));
        assert!(!origin.contains(&OsString::from("-ss")));
        let endpoint = arguments(
            source,
            "mov",
            Selection::AtOrAfter(208896),
            Some("15.000000"),
            2,
        )
        .unwrap();
        assert!(endpoint.contains(&OsString::from("select=gte(pts\\,208896),showinfo")));
        assert_eq!(endpoint.last().unwrap(), "pipe:1");
        assert!(
            arguments(
                source,
                "mov",
                Selection::AtOrAfter((1u128 << 53) + 1),
                None,
                1,
            )
            .is_err()
        );
        assert!(arguments(source, "concat", Selection::FirstDecoded, None, 1).is_err());
        assert!(arguments(source, "mov", Selection::FirstDecoded, None, 0).is_err());
    }

    #[test]
    fn hdr_tone_map_plan_appends_zscale_and_hable_sdr_filtergraph() {
        let source = Path::new("C:/private/hdr.mkv");
        let pq = arguments_with_hdr(
            source,
            "matroska",
            Selection::AtOrAfter(1000),
            None,
            2,
            Some(HdrToneMapPlan {
                transfer: "smpte2084",
                primaries: Some("bt2020"),
                color_space: Some("bt2020nc"),
            }),
        )
        .unwrap();
        let vf = pq
            .windows(2)
            .find_map(|w| (w[0] == "-vf").then(|| w[1].to_string_lossy().into_owned()))
            .unwrap();
        assert!(vf.starts_with("select=gte(pts\\,1000),showinfo,"));
        assert!(
            vf.contains("zscale=tin=smpte2084:pin=bt2020:min=bt2020nc:p=bt2020:t=linear:npl=100")
        );
        assert!(vf.contains("tonemap=tonemap=hable:desat=0"));
        assert!(vf.ends_with("zscale=t=bt709:m=bt709:r=tv,format=rgb24"));

        let hlg = arguments_with_hdr(
            source,
            "mov",
            Selection::FirstDecoded,
            None,
            1,
            Some(HdrToneMapPlan {
                transfer: "arib-std-b67",
                primaries: None,
                color_space: Some("unknown"),
            }),
        )
        .unwrap();
        let hlg_vf = hlg
            .windows(2)
            .find_map(|w| (w[0] == "-vf").then(|| w[1].to_string_lossy().into_owned()))
            .unwrap();
        assert!(
            hlg_vf.contains(
                "zscale=tin=arib-std-b67:pin=bt2020:min=bt2020nc:p=bt2020:t=linear:npl=100"
            )
        );
    }

    #[test]
    fn hdr_tone_map_plan_rejects_bt2020c_matrix_as_unsupported() {
        let source = Path::new("C:/private/hdr.mkv");
        for transfer in ["smpte2084", "arib-std-b67"] {
            for color_space in ["bt2020c", "bt2020_cl"] {
                let err = arguments_with_hdr(
                    source,
                    "mov",
                    Selection::FirstDecoded,
                    None,
                    1,
                    Some(HdrToneMapPlan {
                        transfer,
                        primaries: Some("bt2020"),
                        color_space: Some(color_space),
                    }),
                )
                .unwrap_err();
                assert_eq!(err.code, ErrorCode::Unsupported, "{transfer}/{color_space}");
                assert!(err.message.contains("color matrix"), "{err:?}");
            }
        }
    }
}
