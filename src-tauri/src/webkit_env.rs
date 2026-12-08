//! **WebKitGTK with the NVIDIA driver** (Linux). With the proprietary driver (580 on an
//! RTX 4070), WebKitGTK 2.52 painting with Skia on the GPU froze the web view for good: the
//! web process's main thread spun inside `libnvidia-eglcore` while the compositor thread waited
//! for a lock of `libnvidia-glsi` (the core dumps of every freeze show both). The screen stopped
//! answering, and with it the close of the window (see `lifecycle.rs`). On the table it came out
//! within minutes, just touching cards and putting counters on them.
//!
//! The fix is to keep GL out of the web process's main thread: Skia paints on the CPU (with its
//! own threads, `WEBKIT_SKIA_ENABLE_CPU_RENDERING`) and the composition stays on the GPU, so
//! transforms, the 3D effect and WebGL dice keep their acceleration. Only with the NVIDIA kernel
//! module loaded (`/proc/driver/nvidia/version`, also with the `-open` driver; never with
//! nouveau or Mesa), and never over a value the person has already set.
//!
//! 🛑 It runs first thing in `run()`, before WebKit starts and before any other thread exists
//! (`set_var` is not safe with other threads reading the environment).

/// What is set, and to what.
pub const VARIABLES: [(&str, &str); 1] = [("WEBKIT_SKIA_ENABLE_CPU_RENDERING", "1")];

/// The variables to set: with the NVIDIA driver, those the person has not set already.
pub fn to_set(nvidia: bool, already: impl Fn(&str) -> bool) -> Vec<(&'static str, &'static str)> {
    if !nvidia {
        return Vec::new();
    }
    VARIABLES.into_iter().filter(|(k, _)| !already(k)).collect()
}

/// Prepares WebKitGTK's environment before it starts (Linux only; elsewhere nothing).
pub fn prepare() {
    #[cfg(target_os = "linux")]
    {
        let nvidia = std::path::Path::new("/proc/driver/nvidia/version").exists();
        for (k, v) in to_set(nvidia, |k| std::env::var_os(k).is_some()) {
            std::env::set_var(k, v);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_nvidia_nothing_is_touched() {
        assert!(to_set(false, |_| false).is_empty());
    }

    #[test]
    fn with_nvidia_skia_paints_on_the_cpu() {
        assert_eq!(
            to_set(true, |_| false),
            vec![("WEBKIT_SKIA_ENABLE_CPU_RENDERING", "1")]
        );
    }

    #[test]
    fn what_the_person_set_wins() {
        assert!(to_set(true, |k| k == "WEBKIT_SKIA_ENABLE_CPU_RENDERING").is_empty());
    }
}
