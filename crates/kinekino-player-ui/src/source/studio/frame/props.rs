//! Prop definitions and builder for Studio Snapshot (`FRAME`).
use super::STUDIO_FRAME_CAP_ROWS;
use crate::source::studio::props::{notice_class, t, tab};
use crate::source::{Prop, View};
use kinekino_core::studio::SnapshotTab;
use std::collections::BTreeMap;

pub fn prop_types() -> String {
    let mut s = String::from(
        " studioFrameClass: string; noStudioFrame: boolean; noStudioFrameInspector: boolean; studioFrameTab: string; frameTabRawSel: string; frameTabCropSel: string; frameTabRawState: string; frameTabCropState: string; studioFrameRawClass: string; noStudioFrameRaw: boolean; studioFrameRawTab: string; studioFrameCropClass: string; noStudioFrameCrop: boolean; studioFrameCropTab: string; noStudioFrameMedia: boolean; framePtsValue: string; frameOutValue: string; frameStepDisabled: boolean; frameStepTab: string; frameCaptureDisabled: boolean; frameCaptureTab: string; frameSendCropDisabled: boolean; frameSendCropTab: string; frameCollision: boolean; frameNoticeClass: string; frameNotice: string; frameCapsEmpty: boolean; frameMetaRes: string; frameMetaPts: string; frameMetaColor: string; frameMetaSubMode: string; frameMetaSha: string; frameCapHdrStatus: string; snapSrcValue: string; snapOutValue: string; snapXValue: string; snapYValue: string; snapWValue: string; snapHValue: string; snapSrcMeta: string; snapPresetDisabled: boolean; snapPresetTab: string; snapCollision: boolean; snapExportDisabled: boolean; snapExportTab: string; snapNoticeClass: string; snapNotice: string; snapReceiptText: string;",
    );
    for i in 0..STUDIO_FRAME_CAP_ROWS {
        s.push_str(&format!(
            " noFrameCapRow{i}: boolean; frameCapPath{i}: string; frameCapMeta{i}: string;"
        ));
    }
    s
}

pub fn insert_props(
    view: &View,
    active: bool,
    insp_active: bool,
    out: &mut BTreeMap<String, Prop>,
) {
    let st = &view.studio.snapshot;
    let caps = &view.studio.capabilities;
    let raw_on = active && st.tab == SnapshotTab::RawFrame;
    let crop_on = active && st.tab == SnapshotTab::Crop;
    let panel_cls = |on: bool, base: &str| {
        if on {
            base.to_owned()
        } else {
            format!("{base} kk-studio-off")
        }
    };

    out.insert(
        "studioFrameClass".into(),
        t(&panel_cls(active, "aw-workspace kk-studio-panel")),
    );
    out.insert("noStudioFrame".into(), Prop::Bool(!active));
    out.insert("noStudioFrameInspector".into(), Prop::Bool(!insp_active));
    out.insert("studioFrameTab".into(), tab(active));

    out.insert(
        "frameTabRawSel".into(),
        t(if st.tab == SnapshotTab::RawFrame {
            "true"
        } else {
            "false"
        }),
    );
    out.insert(
        "frameTabCropSel".into(),
        t(if st.tab == SnapshotTab::Crop {
            "true"
        } else {
            "false"
        }),
    );
    out.insert(
        "frameTabRawState".into(),
        t(if st.tab == SnapshotTab::RawFrame {
            "active"
        } else {
            "inactive"
        }),
    );
    out.insert(
        "frameTabCropState".into(),
        t(if st.tab == SnapshotTab::Crop {
            "active"
        } else {
            "inactive"
        }),
    );

    out.insert(
        "studioFrameRawClass".into(),
        t(&panel_cls(raw_on, "kk-studio-subpanel kk-studio-panel")),
    );
    out.insert("noStudioFrameRaw".into(), Prop::Bool(!raw_on));
    out.insert("studioFrameRawTab".into(), tab(raw_on));

    out.insert(
        "studioFrameCropClass".into(),
        t(&panel_cls(crop_on, "kk-studio-subpanel kk-studio-panel")),
    );
    out.insert("noStudioFrameCrop".into(), Prop::Bool(!crop_on));
    out.insert("studioFrameCropTab".into(), tab(crop_on));

    out.insert(
        "noStudioFrameMedia".into(),
        Prop::Bool(!raw_on || !view.has_media),
    );
    out.insert("framePtsValue".into(), t(&st.raw.pts_input));
    out.insert("frameOutValue".into(), t(&st.raw.output_path));
    let can_step = raw_on && view.has_media;
    out.insert("frameStepDisabled".into(), Prop::Bool(!can_step));
    out.insert("frameStepTab".into(), tab(can_step));

    let can_cap = caps.frame_capture && !st.raw.output_path.trim().is_empty() && !st.raw.collision;
    out.insert("frameCaptureDisabled".into(), Prop::Bool(!can_cap));
    out.insert("frameCaptureTab".into(), tab(insp_active && can_cap));

    let locked = st.raw.locked.as_ref();
    let can_send = raw_on && locked.and_then(|l| l.output_sha256.as_ref()).is_some();
    out.insert("frameSendCropDisabled".into(), Prop::Bool(!can_send));
    out.insert("frameSendCropTab".into(), tab(can_send));
    out.insert("frameCollision".into(), Prop::Bool(st.raw.collision));
    out.insert(
        "frameNoticeClass".into(),
        t(notice_class(st.raw.notice_kind)),
    );
    out.insert("frameNotice".into(), t(&st.raw.notice));
    out.insert(
        "frameCapsEmpty".into(),
        Prop::Bool(st.raw.captures.is_empty()),
    );
    out.insert(
        "frameMetaRes".into(),
        t(&locked.map_or_else(|| "—".into(), |l| format!("{} × {}", l.width, l.height))),
    );
    out.insert(
        "frameMetaPts".into(),
        t(&locked.map_or_else(|| "—".into(), |l| format!("{} µs", l.actual_source_pts_us))),
    );
    out.insert(
        "frameMetaColor".into(),
        t(&locked.map_or_else(
            || "—".into(),
            |l| {
                let base = format!(
                    "{} / {}",
                    l.color_space.as_deref().unwrap_or("—"),
                    l.color_transfer.as_deref().unwrap_or("—")
                );
                if l.hdr_detected {
                    format!(
                        "{base} (HDR {} -> {})",
                        l.hdr_format.as_deref().unwrap_or("hdr"),
                        l.tone_mapping_algorithm.as_deref().unwrap_or("sdr")
                    )
                } else {
                    base
                }
            },
        )),
    );
    out.insert(
        "frameMetaSubMode".into(),
        t(
            locked.map_or("separate_tracks_excluded_burn_in_preserved", |l| {
                l.subtitle_mode.as_str()
            }),
        ),
    );
    out.insert(
        "frameMetaSha".into(),
        t(locked
            .and_then(|l| l.output_sha256.as_deref())
            .unwrap_or("—")),
    );
    out.insert(
        "frameCapHdrStatus".into(),
        t(if caps.frame_capture_hdr_tonemap {
            "hdr: tone_map_to_sdr (Hable -> BT.709 SDR · overwrite: false)"
        } else {
            "hdr: unsupported (SDR 전용 · overwrite: false)"
        }),
    );

    for i in 0..STUDIO_FRAME_CAP_ROWS {
        let cap = st.raw.captures.get(i);
        out.insert(format!("noFrameCapRow{i}"), Prop::Bool(cap.is_none()));
        out.insert(
            format!("frameCapPath{i}"),
            t(cap.map_or("", |c| c.output_path.as_str())),
        );
        out.insert(
            format!("frameCapMeta{i}"),
            t(&cap.map_or_else(String::new, |c| {
                format!("{}×{} · {} µs", c.width, c.height, c.actual_source_pts_us)
            })),
        );
    }

    let cr = &st.crop;
    out.insert("snapSrcValue".into(), t(&cr.source_path));
    out.insert("snapOutValue".into(), t(&cr.output_path));
    out.insert("snapXValue".into(), t(&cr.x_input));
    out.insert("snapYValue".into(), t(&cr.y_input));
    out.insert("snapWValue".into(), t(&cr.w_input));
    out.insert("snapHValue".into(), t(&cr.h_input));
    out.insert(
        "snapSrcMeta".into(),
        t(&if cr.source_sha256.is_empty() {
            "SHA256 미확인 (PNG 검사 필요)".into()
        } else {
            format!(
                "{} × {} · {} B · SHA256: {}…",
                cr.source_width,
                cr.source_height,
                cr.source_bytes,
                cr.source_sha256.get(..12).unwrap_or(&cr.source_sha256)
            )
        }),
    );
    let preset_ok = crop_on && cr.source_width > 0 && cr.source_height > 0;
    out.insert("snapPresetDisabled".into(), Prop::Bool(!preset_ok));
    out.insert("snapPresetTab".into(), tab(preset_ok));
    out.insert("snapCollision".into(), Prop::Bool(cr.collision));
    let can_export = caps.snapshot_export
        && !cr.source_path.trim().is_empty()
        && !cr.source_sha256.is_empty()
        && !cr.output_path.trim().is_empty()
        && !cr.collision;
    out.insert("snapExportDisabled".into(), Prop::Bool(!can_export));
    out.insert("snapExportTab".into(), tab(crop_on && can_export));
    out.insert("snapNoticeClass".into(), t(notice_class(cr.notice_kind)));
    out.insert("snapNotice".into(), t(&cr.notice));
    out.insert(
        "snapReceiptText".into(),
        t(&cr.receipt.as_ref().map_or_else(
            || "내보낸 스냅샷 없음".into(),
            |r| {
                format!(
                    "{} ({}×{} -> crop {}×{} · metadata_preserved: {})",
                    r.output_path,
                    r.source_width,
                    r.source_height,
                    r.width,
                    r.height,
                    r.metadata_preserved
                )
            },
        )),
    );
}
