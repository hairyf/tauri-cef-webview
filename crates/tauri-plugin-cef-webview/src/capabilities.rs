use serde::Serialize;

use crate::Config;

/// Global set by the plugin's initialization script before any page script runs.
pub const GLOBAL: &str = "__CEF_WEBVIEW_CAPABILITIES__";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Supported,
    Degraded,
    Unsupported,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Platform,
    Runtime,
    Build,
    Config,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Capability {
    pub status: Status,
    pub source: Source,
    pub detail: String,
}

impl Capability {
    fn new(status: Status, source: Source, detail: impl Into<String>) -> Self {
        Self {
            status,
            source,
            detail: detail.into(),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeInfo {
    pub name: &'static str,
    pub module: &'static str,
    pub plugin_version: &'static str,
    #[serde(flatten)]
    pub capability: Capability,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformInfo {
    pub os: &'static str,
    pub arch: &'static str,
    #[serde(flatten)]
    pub capability: Capability,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum RendererMode {
    NativeChild,
    Offscreen,
    Unsupported,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RendererInfo {
    pub mode: RendererMode,
    #[serde(flatten)]
    pub capability: Capability,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Features {
    pub multiple_windows: Capability,
    pub popups: Capability,
    pub zoom: Capability,
    pub visual_zoom: Capability,
    pub devtools: Capability,
    pub scripts: Capability,
    pub preload: Capability,
    pub downloads: Capability,
    pub storage_partition: Capability,
    pub printing: Capability,
    pub pdf: Capability,
    pub capture: Capability,
    pub find_in_page: Capability,
    pub input: Capability,
    pub ipc: Capability,
    pub crash_reporting: Capability,
}

impl Features {
    fn unsupported(detail: &str) -> Self {
        let feature = || Capability::new(Status::Unsupported, Source::Platform, detail);
        Self {
            multiple_windows: feature(),
            popups: feature(),
            zoom: feature(),
            visual_zoom: feature(),
            devtools: feature(),
            scripts: feature(),
            preload: feature(),
            downloads: feature(),
            storage_partition: feature(),
            printing: feature(),
            pdf: feature(),
            capture: feature(),
            find_in_page: feature(),
            input: feature(),
            ipc: feature(),
            crash_reporting: feature(),
        }
    }
}

/// Frozen capability matrix of the running build and configuration.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Capabilities {
    pub detected: bool,
    pub runtime: RuntimeInfo,
    pub platform: PlatformInfo,
    pub renderer: RendererInfo,
    pub features: Features,
}

fn supported(source: Source, detail: impl Into<String>) -> Capability {
    Capability::new(Status::Supported, source, detail)
}

fn degraded(source: Source, detail: impl Into<String>) -> Capability {
    Capability::new(Status::Degraded, source, detail)
}

fn unsupported(source: Source, detail: impl Into<String>) -> Capability {
    Capability::new(Status::Unsupported, source, detail)
}

/// Detects the platform and compiled features once; callers must reuse the result.
pub fn detect(config: &Config) -> Capabilities {
    let os = std::env::consts::OS;
    let arch = std::env::consts::ARCH;
    let platform_supported = matches!(os, "windows" | "macos" | "linux");
    let platform_detail = if platform_supported {
        format!("CEF runs on {os}/{arch}.")
    } else {
        format!("CEF has no {os}/{arch} runtime; <webview> creation is rejected.")
    };

    let runtime_detail = if platform_supported {
        "Only the CEF runtime is supported; the host application selects it at startup."
    } else {
        "The application is not running the CEF runtime."
    };
    let offscreen_built = cfg!(feature = "offscreen");
    let preload_built = cfg!(feature = "preload");

    let renderer = if !platform_supported {
        RendererInfo {
            mode: RendererMode::Unsupported,
            capability: unsupported(Source::Platform, platform_detail.clone()),
        }
    } else if config.offscreen {
        if offscreen_built {
            RendererInfo {
                mode: RendererMode::Offscreen,
                capability: supported(
                    Source::Config,
                    "Off-screen CEF browser painted into a canvas inside the element.",
                ),
            }
        } else {
            RendererInfo {
                mode: RendererMode::NativeChild,
                capability: degraded(
                    Source::Build,
                    "`Config::offscreen` was requested but the plugin was built without the `offscreen` feature; the webview renders as a native child view.",
                ),
            }
        }
    } else {
        RendererInfo {
            mode: RendererMode::NativeChild,
            capability: supported(
                Source::Config,
                "Native CEF child view above the host page; host CSS cannot clip or stack over it.",
            ),
        }
    };

    let features = if platform_supported {
        let native_input = !(config.offscreen && offscreen_built);
        Features {
            multiple_windows: supported(
                Source::Runtime,
                "Each <webview> element owns an independent child webview.",
            ),
            popups: degraded(
                Source::Runtime,
                "With `allowpopups`, popups open as CEF-owned native windows and the element emits `new-window`; `event.newGuest` and element-level popup control are unavailable.",
            ),
            zoom: supported(
                Source::Runtime,
                "CEF zoom applies to the guest and survives navigation.",
            ),
            visual_zoom: unsupported(
                Source::Runtime,
                "CEF exposes no pinch/visual zoom limit API; `setVisualZoomLevelLimits` warns and resolves.",
            ),
            devtools: degraded(
                Source::Runtime,
                "The CEF devtools window opens; devtools focus state is not reported and `inspectElement` cannot select a node.",
            ),
            scripts: supported(
                Source::Runtime,
                "The `js`/`css` attributes, `Config::js/css`, `executeJavaScript`, `insertCSS` and `removeInsertedCSS` inject into the guest.",
            ),
            preload: if preload_built {
                supported(
                    Source::Build,
                    "Runs in the CEF isolated world `preload` before page scripts.",
                )
            } else {
                degraded(
                    Source::Build,
                    "The plugin was built without the `preload` feature; the preload runs in the guest page's own world and is reported with a warning.",
                )
            },
            downloads: degraded(
                Source::Runtime,
                "`downloadURL` starts a guest-side anchor download; `headers` is rejected and no download lifecycle events are exposed.",
            ),
            storage_partition: unsupported(
                Source::Runtime,
                "CEF sessions are process-wide; the `partition` attribute is ignored and immutable after attach.",
            ),
            printing: supported(Source::Runtime, "Opens the native print dialog on desktop."),
            pdf: unsupported(
                Source::Runtime,
                "The CEF runtime exposes no print-to-PDF seam.",
            ),
            capture: unsupported(
                Source::Runtime,
                "The CEF runtime exposes no page screenshot seam.",
            ),
            find_in_page: degraded(
                Source::Runtime,
                "Guest-side `window.find` emulation; not Chromium's native find-in-page.",
            ),
            input: if native_input {
                degraded(
                    Source::Runtime,
                    "Synthetic DOM events in the guest; not routed through the native input stack.",
                )
            } else {
                supported(Source::Runtime, "Native CEF input events.")
            },
            ipc: degraded(
                Source::Runtime,
                "Delivered to the guest `ipcRenderer` shim on the main frame; `sendToFrame` ignores the frame id.",
            ),
            crash_reporting: unsupported(
                Source::Runtime,
                "CEF renderer termination is not surfaced; `isCrashed` stays false.",
            ),
        }
    } else {
        Features::unsupported(&platform_detail)
    };

    Capabilities {
        detected: true,
        runtime: RuntimeInfo {
            name: "cef",
            module: "tauri-runtime-cef",
            plugin_version: env!("CARGO_PKG_VERSION"),
            capability: if platform_supported {
                supported(Source::Runtime, runtime_detail)
            } else {
                unsupported(Source::Platform, runtime_detail)
            },
        },
        platform: PlatformInfo {
            os,
            arch,
            capability: if platform_supported {
                supported(Source::Platform, platform_detail.clone())
            } else {
                unsupported(Source::Platform, platform_detail)
            },
        },
        renderer,
        features,
    }
}

/// Builds the document-start script that freezes [`Capabilities`] for the page.
pub fn initialization_script(capabilities: &Capabilities) -> String {
    let json = serde_json::to_string(capabilities).expect("capabilities are serializable");
    format!("window.{GLOBAL} = {};", json.replace('<', "\\u003c"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(offscreen: bool) -> Config {
        Config {
            offscreen,
            ..Config::default()
        }
    }

    #[test]
    fn detection_is_frozen_once() {
        let capabilities = detect(&config(false));
        assert!(capabilities.detected);
        assert_eq!(capabilities.platform.os, std::env::consts::OS);
        assert_eq!(capabilities.runtime.plugin_version, env!("CARGO_PKG_VERSION"));
        assert!(matches!(
            capabilities.features.storage_partition.status,
            Status::Unsupported
        ));
    }

    #[test]
    fn renderer_follows_the_compiled_features() {
        assert_eq!(
            detect(&config(false)).renderer.mode,
            RendererMode::NativeChild
        );
        let offscreen = detect(&config(true));
        if cfg!(feature = "offscreen") {
            assert_eq!(offscreen.renderer.mode, RendererMode::Offscreen);
            assert_eq!(offscreen.renderer.capability.status, Status::Supported);
        } else {
            assert_eq!(offscreen.renderer.mode, RendererMode::NativeChild);
            assert_eq!(offscreen.renderer.capability.status, Status::Degraded);
        }
    }

    #[test]
    fn preload_reports_the_compiled_world() {
        let preload = detect(&config(false)).features.preload.status;
        if cfg!(feature = "preload") {
            assert_eq!(preload, Status::Supported);
        } else {
            assert_eq!(preload, Status::Degraded);
        }
    }

    #[test]
    fn parity_gaps_are_explicit() {
        let features = detect(&config(false)).features;
        for capability in [
            features.storage_partition,
            features.pdf,
            features.capture,
            features.visual_zoom,
            features.crash_reporting,
        ] {
            assert_eq!(capability.status, Status::Unsupported);
            assert!(!capability.detail.is_empty());
        }
    }

    #[test]
    fn initialization_script_escapes_markup() {
        let script = initialization_script(&detect(&config(false)));
        assert!(script.starts_with("window.__CEF_WEBVIEW_CAPABILITIES__ = "));
        assert!(!script.contains('<'));
    }
}
