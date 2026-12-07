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

fn hdr_capability() -> Option<(String, bool)> {
    let (code, capabilities) = call(&request("capabilities", json!({})));
    assert_eq!(code, Some(0), "{capabilities}");
    let fc = &capabilities["data"]["frame_capture"];
    let dep = &fc["dependency"];
    if dep["available"] != true {
        return None;
    }
    let ffmpeg = dep["ffmpeg_path"].as_str()?.to_owned();
    let tonemap = dep["hdr_tone_mapping"] == true && fc["hdr"] == "tone_map_to_sdr";
    Some((ffmpeg, tonemap))
}

fn run(command: &mut Command) {
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn make_hdr_source(ffmpeg: &str, out: &Path, transfer: &str) {
    run(Command::new(ffmpeg)
        .args(["-v", "error", "-nostdin", "-f", "lavfi", "-i"])
        .arg("testsrc2=size=96x64:rate=12:duration=1")
        .args([
            "-an",
            "-c:v",
            "libx264",
            "-bf",
            "0",
            "-pix_fmt",
            "yuv420p10le",
        ])
        .args([
            "-color_primaries",
            "bt2020",
            "-color_trc",
            transfer,
            "-colorspace",
            "bt2020nc",
            "-color_range",
            "tv",
            "-threads",
            "2",
        ])
        .arg(out));
}

#[test]
fn pq_and_hlg_hdr_sources_are_detected_tonemapped_to_sdr_rgb24_png_with_explicit_metadata() {
    let fixture = Fixture::new("pq-hlg");
    let Some((ffmpeg, tonemap_ready)) = hdr_capability() else {
        return;
    };
    assert!(
        tonemap_ready,
        "installed FFmpeg must expose hdr_tone_mapping=true and frame_capture.hdr=tone_map_to_sdr"
    );

    for (file, transfer, expected_format) in [
        ("pq.mp4", "smpte2084", "pq_smpte2084"),
        ("hlg.mkv", "arib-std-b67", "hlg_arib_std_b67"),
    ] {
        let source = fixture.path(file);
        make_hdr_source(&ffmpeg, &source, transfer);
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
        assert_eq!(data["source_color_primaries"], "bt2020", "{file}: {data}");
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
        let reader = decoder.read_info().unwrap();
        let info = reader.info();
        assert_eq!(info.color_type, png::ColorType::Rgb);
        assert_eq!(info.bit_depth, png::BitDepth::Eight);
        assert_eq!((info.width, info.height), (96, 64));
    }
}
