//! Layer order, visibility, lock guard, and transform state transitions for Studio Asset2d (`A2D`).
use super::ops::refresh_if_ready;
use crate::controller::{Controller, Engine};
use kinekino_core::studio::{AssetAlphaModeDto, AssetLayerConfigDto, AssetPivotPresetDto};

pub(super) fn sync_inputs_from_selected(
    layers: &[AssetLayerConfigDto],
    selected: usize,
    threshold_input: &mut String,
    feather_input: &mut String,
    pivot_x_input: &mut String,
    pivot_y_input: &mut String,
) {
    if let Some(l) = layers.get(selected) {
        *threshold_input = ((l.mask_threshold * 255.0).round() as u32)
            .min(255)
            .to_string();
        *feather_input = l.feather_radius.to_string();
        *pivot_x_input = l.pivot_x_norm.to_string();
        *pivot_y_input = l.pivot_y_norm.to_string();
    }
}

fn guard_unlocked<E: Engine>(ctl: &mut Controller<E>) -> Option<usize> {
    let a = &mut ctl.view.studio.asset2d;
    let idx = a.selected_layer;
    let layer = a.layers.get(idx)?;
    if layer.locked {
        a.notice = format!("잠긴 레이어({})는 편집할 수 없습니다.", layer.layer_id);
        a.notice_kind = "warning";
        return None;
    }
    Some(idx)
}

pub(super) fn select<E: Engine>(ctl: &mut Controller<E>, idx: usize) {
    let a = &mut ctl.view.studio.asset2d;
    if idx >= a.layers.len() {
        return;
    }
    a.selected_layer = idx;
    sync_inputs_from_selected(
        &a.layers,
        a.selected_layer,
        &mut a.threshold_input,
        &mut a.feather_input,
        &mut a.pivot_x_input,
        &mut a.pivot_y_input,
    );
}

pub(super) fn toggle_visible<E: Engine>(ctl: &mut Controller<E>, idx: usize) {
    let a = &mut ctl.view.studio.asset2d;
    let Some(layer) = a.layers.get_mut(idx) else {
        return;
    };
    if layer.locked {
        a.notice = format!(
            "잠긴 레이어({})의 표시 상태는 변경할 수 없습니다.",
            layer.layer_id
        );
        a.notice_kind = "warning";
        return;
    }
    layer.visible = !layer.visible;
    refresh_if_ready(ctl);
}

pub(super) fn toggle_lock<E: Engine>(ctl: &mut Controller<E>, idx: usize) {
    let a = &mut ctl.view.studio.asset2d;
    let Some(layer) = a.layers.get_mut(idx) else {
        return;
    };
    layer.locked = !layer.locked;
    a.notice = if layer.locked {
        format!("레이어 {} 잠금 활성화.", layer.layer_id)
    } else {
        format!("레이어 {} 잠금 해제.", layer.layer_id)
    };
    a.notice_kind = "info";
}

pub(super) fn move_layer<E: Engine>(ctl: &mut Controller<E>, up: bool) {
    let a = &mut ctl.view.studio.asset2d;
    let idx = a.selected_layer;
    if idx >= a.layers.len() {
        return;
    }
    let target = if up {
        let Some(prev) = idx.checked_sub(1) else {
            return;
        };
        prev
    } else {
        if idx + 1 >= a.layers.len() {
            return;
        }
        idx + 1
    };
    if a.layers[idx].locked {
        a.notice = format!(
            "잠긴 레이어({})는 순서를 변경할 수 없습니다.",
            a.layers[idx].layer_id
        );
        a.notice_kind = "warning";
        return;
    }
    if a.layers[target].locked {
        a.notice = format!(
            "잠긴 레이어({})와 순서를 바꿀 수 없습니다.",
            a.layers[target].layer_id
        );
        a.notice_kind = "warning";
        return;
    }
    a.layers.swap(idx, target);
    a.selected_layer = target;
    refresh_if_ready(ctl);
}

pub(super) fn set_threshold<E: Engine>(ctl: &mut Controller<E>, s: &str) {
    let Some(idx) = guard_unlocked(ctl) else {
        return;
    };
    let a = &mut ctl.view.studio.asset2d;
    a.threshold_input = s.to_owned();
    if let Ok(v) = s.trim().parse::<u32>() {
        a.layers[idx].mask_threshold = f64::from(v.min(255)) / 255.0;
        refresh_if_ready(ctl);
    }
}

pub(super) fn set_feather<E: Engine>(ctl: &mut Controller<E>, s: &str) {
    let Some(idx) = guard_unlocked(ctl) else {
        return;
    };
    let a = &mut ctl.view.studio.asset2d;
    a.feather_input = s.to_owned();
    if let Ok(v) = s.trim().parse::<u32>() {
        a.layers[idx].feather_radius = v.min(64);
        refresh_if_ready(ctl);
    }
}

pub(super) fn set_alpha_mode<E: Engine>(ctl: &mut Controller<E>, mode: AssetAlphaModeDto) {
    let Some(idx) = guard_unlocked(ctl) else {
        return;
    };
    ctl.view.studio.asset2d.layers[idx].alpha_mode = mode;
    refresh_if_ready(ctl);
}

pub(super) fn set_pivot_preset<E: Engine>(ctl: &mut Controller<E>, preset: AssetPivotPresetDto) {
    let Some(idx) = guard_unlocked(ctl) else {
        return;
    };
    let a = &mut ctl.view.studio.asset2d;
    let layer = &mut a.layers[idx];
    layer.pivot_preset = preset;
    match preset {
        AssetPivotPresetDto::Center => {
            layer.pivot_x_norm = 500_000;
            layer.pivot_y_norm = 500_000;
        }
        AssetPivotPresetDto::Bottom => {
            layer.pivot_x_norm = 500_000;
            layer.pivot_y_norm = 1_000_000;
        }
        AssetPivotPresetDto::Custom => {}
    }
    a.pivot_x_input = layer.pivot_x_norm.to_string();
    a.pivot_y_input = layer.pivot_y_norm.to_string();
    refresh_if_ready(ctl);
}

pub(super) fn set_pivot_x<E: Engine>(ctl: &mut Controller<E>, s: &str) {
    let Some(idx) = guard_unlocked(ctl) else {
        return;
    };
    let a = &mut ctl.view.studio.asset2d;
    a.pivot_x_input = s.to_owned();
    if let Ok(v) = s.trim().parse::<u32>() {
        a.layers[idx].pivot_preset = AssetPivotPresetDto::Custom;
        a.layers[idx].pivot_x_norm = v.min(1_000_000);
        refresh_if_ready(ctl);
    }
}

pub(super) fn set_pivot_y<E: Engine>(ctl: &mut Controller<E>, s: &str) {
    let Some(idx) = guard_unlocked(ctl) else {
        return;
    };
    let a = &mut ctl.view.studio.asset2d;
    a.pivot_y_input = s.to_owned();
    if let Ok(v) = s.trim().parse::<u32>() {
        a.layers[idx].pivot_preset = AssetPivotPresetDto::Custom;
        a.layers[idx].pivot_y_norm = v.min(1_000_000);
        refresh_if_ready(ctl);
    }
}

pub(super) fn toggle_trim<E: Engine>(ctl: &mut Controller<E>) {
    let Some(idx) = guard_unlocked(ctl) else {
        return;
    };
    let l = &mut ctl.view.studio.asset2d.layers[idx];
    l.trim = !l.trim;
    refresh_if_ready(ctl);
}
