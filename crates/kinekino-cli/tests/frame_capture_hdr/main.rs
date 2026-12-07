//! HDR (`smpte2084` PQ / `arib-std-b67` HLG) frame capture & SDR BT.709 tone-mapping CLI contract.
use serde_json::{Value, json};
use std::{
    io::{Cursor, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

struct Fixture(PathBuf);

impl Fixture {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("kk-hdr-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn call(request: &Value) -> (Option<i32>, Value) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_kinekino"))
        .args(["--input", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(request.to_string().as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    (
        output.status.code(),
        serde_json::from_slice(&output.stdout).unwrap(),
    )
}

fn request(command: &str, payload: Value) -> Value {
    json!({"command":command,"context":{"request_id":"hdr-frame-capture","api_version":"1"},"payload":payload})
}

struct HdrCapability {
    ffmpeg: String,
    hdr_tone_mapping: bool,
    hdr_mode: String,
}

fn hdr_capability() -> Option<HdrCapability> {
    let (code, capabilities) = call(&request("capabilities", json!({})));
    assert_eq!(code, Some(0), "{capabilities}");
    let fc = &capabilities["data"]["frame_capture"];
    let dep = &fc["dependency"];
    if dep["available"] != true {
        return None;
    }
    let ffmpeg = dep["ffmpeg_path"].as_str()?.to_owned();
    let hdr_tone_mapping = dep["hdr_tone_mapping"] == true;
    let hdr_mode = fc["hdr"].as_str().unwrap_or_default().to_owned();
    Some(HdrCapability {
        ffmpeg,
        hdr_tone_mapping,
        hdr_mode,
    })
}

fn run(command: &mut Command) {
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn make_hdr_source(
    ffmpeg: &str,
    out: &Path,
    transfer: &str,
    primaries: Option<&str>,
    colorspace: Option<&str>,
) {
    let mut setparams = format!("range=tv:color_trc={transfer}");
    if let Some(primaries) = primaries {
        setparams.push_str(&format!(":color_primaries={primaries}"));
    }
    if let Some(colorspace) = colorspace {
        setparams.push_str(&format!(":colorspace={colorspace}"));
    }
    let filter = format!("format=yuv420p10le,setparams={setparams}");
    let mut cmd = Command::new(ffmpeg);
    cmd.args(["-v", "error", "-nostdin", "-f", "lavfi", "-i"])
        .arg("testsrc2=size=96x64:rate=12:duration=1")
        .args([
            "-vf",
            &filter,
            "-an",
            "-c:v",
            "libx264",
            "-bf",
            "0",
            "-pix_fmt",
            "yuv420p10le",
            "-color_trc",
            transfer,
            "-color_range",
            "tv",
            "-threads",
            "2",
        ]);
    if let Some(primaries) = primaries {
        cmd.args(["-color_primaries", primaries]);
    }
    if let Some(colorspace) = colorspace {
        cmd.args(["-colorspace", colorspace]);
    }
    cmd.arg(out);
    run(&mut cmd);
}

#[test]
fn pq_and_hlg_hdr_sources_are_detected_tonemapped_to_sdr_rgb24_png_with_explicit_metadata() {
    let fixture = Fixture::new("pq-hlg");
    let Some(cap) = hdr_capability() else {
        return;
    };
    if !cap.hdr_tone_mapping {
        assert_eq!(cap.hdr_mode, "unsupported");
        let source = fixture.path("pq_unsupported.mp4");
        make_hdr_source(
            &cap.ffmpeg,
            &source,
            "smpte2084",
            Some("bt2020"),
            Some("bt2020nc"),
        );
        let output = fixture.path("pq_unsupported.png");
        let (code, response) = call(&request(
            "production.capture_frame",
            json!({
                "source_path": source,
                "source_pts_us": "250000",
                "output_path": output
            }),
        ));
        assert_eq!(code, Some(3), "{response}");
        assert_eq!(response["ok"], false, "{response}");
        assert_eq!(response["error"]["code"], "unsupported", "{response}");
        assert!(!output.exists());
        return;
    }
    assert_eq!(
        cap.hdr_mode, "tone_map_to_sdr",
        "hdr_tone_mapping=true must report frame_capture.hdr=tone_map_to_sdr"
    );

    for (file, transfer, expected_format, primaries, colorspace) in [
        (
            "pq.mp4",
            "smpte2084",
            "pq_smpte2084",
            Some("bt2020"),
            Some("bt2020nc"),
        ),
        (
            "hlg.mkv",
            "arib-std-b67",
            "hlg_arib_std_b67",
            Some("bt2020"),
            Some("bt2020nc"),
        ),
        ("pq_unknown.mp4", "smpte2084", "pq_smpte2084", None, None),
        (
            "hlg_unknown.mkv",
            "arib-std-b67",
            "hlg_arib_std_b67",
            None,
            None,
        ),
    ] {
        let source = fixture.path(file);
        make_hdr_source(&cap.ffmpeg, &source, transfer, primaries, colorspace);
        let output = fixture.path(&format!("{file}.png"));
        let (code, response) = call(&request(
            "production.capture_frame",
            json!({
                "source_path": source,
                "source_pts_us": "250000",
                "output_path": output
            }),
        ));
        assert_eq!(code, Some(0), "{file}: {response}");
        let data = &response["data"];
        assert_eq!(data["hdr_detected"], true, "{file}: {data}");
        assert_eq!(data["hdr_format"], expected_format, "{file}: {data}");
        assert_eq!(data["tone_mapping_applied"], true, "{file}: {data}");
        assert_eq!(
            data["tone_mapping_algorithm"], "hable_bt709_sdr",
            "{file}: {data}"
        );
        assert_eq!(data["source_color_transfer"], transfer, "{file}: {data}");
        if let Some(expected_primaries) = primaries {
            assert_eq!(
                data["source_color_primaries"], expected_primaries,
                "{file}: {data}"
            );
        } else {
            assert!(
                data["source_color_primaries"].is_null()
                    || data["source_color_primaries"] == "unknown"
                    || data["source_color_primaries"] == "unspecified",
                "{file}: unexpected primaries: {data}"
            );
        }
        assert_eq!(data["source_pix_fmt"], "yuv420p10le", "{file}: {data}");
        assert!(
            data["limitations"]
                .as_array()
                .unwrap()
                .iter()
                .any(|line| line
                    .as_str()
                    .is_some_and(|text| text.contains("tone-mapped") && text.contains("SDR"))),
            "{file}: missing explicit HDR tone-mapping SDR limitation: {data}"
        );

        let png_bytes = std::fs::read(&output).unwrap();
        let decoder = png::Decoder::new(Cursor::new(&png_bytes));
        let mut reader = decoder.read_info().unwrap();
        let info = reader.info().clone();
        assert_eq!(info.color_type, png::ColorType::Rgb);
        assert_eq!(info.bit_depth, png::BitDepth::Eight);
        assert_eq!((info.width, info.height), (96, 64));
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        let frame = reader.next_frame(&mut pixels).unwrap();
        assert!(pixels[..frame.buffer_size()].iter().any(|&b| b != 0));
    }

    let bt2020c_source = fixture.path("pq_bt2020c.mp4");
    make_hdr_source(
        &cap.ffmpeg,
        &bt2020c_source,
        "smpte2084",
        Some("bt2020"),
        Some("bt2020c"),
    );
    let bt2020c_out = fixture.path("pq_bt2020c.mp4.png");
    let (code, response) = call(&request(
        "production.capture_frame",
        json!({
            "source_path": bt2020c_source,
            "source_pts_us": "250000",
            "output_path": bt2020c_out
        }),
    ));
    assert_eq!(code, Some(3), "pq_bt2020c: {response}");
    assert_eq!(response["ok"], false, "pq_bt2020c: {response}");
    assert_eq!(
        response["error"]["code"], "unsupported",
        "pq_bt2020c: {response}"
    );
    assert!(!bt2020c_out.exists(), "pq_bt2020c must not write output");
}
