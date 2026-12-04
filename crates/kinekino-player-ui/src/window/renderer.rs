//! Player window renderer choice and status reporting (ADR 20261109041206).
//! Maps 1:1 to Meari's `WindowRendererChoice`; CPU stays the default with no silent fallback.
use meari_native::infrastructure::window::{
    WindowBackend, WindowRendererChoice, WindowRendererStatus,
};

/// Presentation-only renderer choice (ADR 20261109041206 decision 2).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum RendererChoice {
    #[default]
    Cpu,
    /// Hardware GPU only; fails visibly instead of falling back to CPU or software GPU.
    Gpu,
    /// Diagnostic opt-in allowing a software wgpu adapter; explicitly reported.
    GpuAllowSoftware,
}

impl RendererChoice {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "cpu" => Ok(Self::Cpu),
            "gpu" => Ok(Self::Gpu),
            "gpu-allow-software" => Ok(Self::GpuAllowSoftware),
            other => Err(format!(
                "unknown --renderer {other:?}; expected cpu, gpu, or gpu-allow-software"
            )),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cpu => "cpu",
            Self::Gpu => "gpu",
            Self::GpuAllowSoftware => "gpu-allow-software",
        }
    }

    pub(crate) fn to_meari(self) -> WindowRendererChoice {
        match self {
            Self::Cpu => WindowRendererChoice::Cpu,
            Self::Gpu => WindowRendererChoice::Gpu,
            Self::GpuAllowSoftware => WindowRendererChoice::GpuAllowSoftware,
        }
    }
}

/// Requested and actual renderer backend reported by `--smoke` (ADR 20261109041206).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RendererReport {
    pub requested: &'static str,
    pub actual: Option<&'static str>,
    pub software_fallback: bool,
    pub adapter: Option<String>,
    pub error: Option<String>,
}

impl Default for RendererReport {
    fn default() -> Self {
        Self {
            requested: RendererChoice::Cpu.as_str(),
            actual: None,
            software_fallback: false,
            adapter: None,
            error: None,
        }
    }
}

impl RendererReport {
    pub(crate) fn from_status(
        choice: RendererChoice,
        status: Option<WindowRendererStatus>,
    ) -> Self {
        let Some(status) = status else {
            return Self {
                requested: choice.as_str(),
                ..Self::default()
            };
        };
        let actual = status.selected.map(|b| match b {
            WindowBackend::VelloCpu => "vello-cpu",
            WindowBackend::VelloGpu => "vello-gpu",
        });
        Self {
            requested: choice.as_str(),
            actual,
            software_fallback: status.software_fallback,
            adapter: status.adapter,
            error: status.error,
        }
    }
}

/// Formats a GPU selection/initialization failure pointing the user to `--renderer cpu`.
pub(crate) fn format_renderer_error(
    choice: RendererChoice,
    cause: impl std::fmt::Display,
) -> String {
    if choice == RendererChoice::Cpu {
        format!("player window renderer error: {cause}")
    } else {
        format!(
            "GPU renderer ({}) unavailable: {cause}; use --renderer cpu to open the window with the CPU renderer",
            choice.as_str()
        )
    }
}

#[derive(Debug)]
pub struct HostError(pub(crate) String);
impl std::fmt::Display for HostError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for HostError {}

/// The OS title bar text: the open file, then the product.
pub(crate) fn window_title(title: &str) -> String {
    if title.is_empty() {
        crate::PRODUCT.to_owned()
    } else {
        format!("{title} — {}", crate::PRODUCT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_cpu_and_parser_maps_all_three_choices() {
        assert_eq!(RendererChoice::default(), RendererChoice::Cpu);
        assert_eq!(RendererChoice::parse("cpu").unwrap(), RendererChoice::Cpu);
        assert_eq!(RendererChoice::parse("gpu").unwrap(), RendererChoice::Gpu);
        assert_eq!(
            RendererChoice::parse("gpu-allow-software").unwrap(),
            RendererChoice::GpuAllowSoftware
        );
        assert!(RendererChoice::parse("opengl").is_err());
        assert_eq!(RendererChoice::Cpu.to_meari(), WindowRendererChoice::Cpu);
        assert_eq!(RendererChoice::Gpu.to_meari(), WindowRendererChoice::Gpu);
        assert_eq!(
            RendererChoice::GpuAllowSoftware.to_meari(),
            WindowRendererChoice::GpuAllowSoftware
        );
    }

    #[test]
    fn report_preserves_requested_actual_and_never_fabricates_success() {
        let empty = RendererReport::from_status(RendererChoice::Gpu, None);
        assert_eq!(empty.requested, "gpu");
        assert_eq!(empty.actual, None);

        let gpu = RendererReport::from_status(
            RendererChoice::Gpu,
            Some(WindowRendererStatus {
                selected: Some(WindowBackend::VelloGpu),
                software_fallback: false,
                adapter: Some("Test GPU".into()),
                error: None,
            }),
        );
        assert_eq!(gpu.actual, Some("vello-gpu"));
        assert!(!gpu.software_fallback);
        assert_eq!(gpu.adapter.as_deref(), Some("Test GPU"));

        let err = format_renderer_error(RendererChoice::Gpu, "no hardware adapter");
        assert!(err.contains("--renderer cpu"), "{err}");
    }
}
