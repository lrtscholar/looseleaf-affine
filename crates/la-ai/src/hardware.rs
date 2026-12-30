//! Cross-platform hardware profiling and Late-2026 commercial-safe (Apache 2.0 / MIT)
//! local model recommendations.

use la_model::HardwareProfile;

/// Detect the current host's OS, architecture, logical CPU core count, and total RAM.
///
/// Uses `/proc/meminfo` on Linux/Android, `sysctl -n hw.memsize` on macOS, and a safe
/// conservative fallback on other targets so builds remain 100% pure-Rust and portable.
#[must_use]
pub fn detect_hardware_profile() -> HardwareProfile {
    let os = std::env::consts::OS.to_owned();
    let arch = std::env::consts::ARCH.to_owned();
    let cpu_cores = std::thread::available_parallelism()
        .map(std::num::NonZeroUsize::get)
        .unwrap_or(4);
    let total_ram_gb = detect_total_ram_gb().unwrap_or(8.0);
    let (tier, llm, embedder, reranker) = recommend_models_for_ram(total_ram_gb);

    HardwareProfile {
        os,
        arch,
        cpu_cores,
        total_ram_gb,
        recommended_tier: tier.to_owned(),
        recommended_llm: llm.to_owned(),
        recommended_embedder: embedder.to_owned(),
        recommended_reranker: reranker.to_owned(),
    }
}

/// Map total system RAM (in GiB) to commercial-safe Apache 2.0 / MIT model recommendations.
#[must_use]
pub fn recommend_models_for_ram(
    total_ram_gb: f64,
) -> (&'static str, &'static str, &'static str, &'static str) {
    if total_ram_gb < 8.0 {
        (
            "edge",
            "Gemma 4 E2B (Apache 2.0, Q4)",
            "EmbeddingGemma 2 (MRL 256-d INT8)",
            "FlashRank MiniLM-L6-v2 (MIT)",
        )
    } else if total_ram_gb < 16.0 {
        (
            "compact",
            "Gemma 4 E4B (Apache 2.0, Q4)",
            "EmbeddingGemma 2 (MRL 256-d INT8)",
            "FlashRank BGE-reranker (Apache 2.0)",
        )
    } else if total_ram_gb < 32.0 {
        (
            "standard",
            "Qwen3.5-4B (Apache 2.0, Q4_K_M)",
            "Qwen3-Embedding-4B (MRL 256-d INT8)",
            "Qwen3-Reranker-0.6B (Apache 2.0)",
        )
    } else if total_ram_gb < 64.0 {
        (
            "pro",
            "Qwen3.5-35B-A3B (Apache 2.0, Q4_K_M)",
            "Qwen3-Embedding-4B (MRL 256-d INT8)",
            "Qwen3-Reranker-4B (Apache 2.0)",
        )
    } else {
        (
            "workstation",
            "Qwen3.5-122B-A10B (Apache 2.0, Q4_K_M)",
            "Qwen3-Embedding-8B (MRL 256-d INT8)",
            "Qwen3-Reranker-8B (Apache 2.0)",
        )
    }
}

fn round_tenth(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

#[cfg(any(target_os = "linux", target_os = "android"))]
fn detect_total_ram_gb() -> Option<f64> {
    let meminfo = std::fs::read_to_string("/proc/meminfo").ok()?;
    parse_proc_meminfo_gb(&meminfo)
}

#[cfg(target_os = "macos")]
fn detect_total_ram_gb() -> Option<f64> {
    let output = std::process::Command::new("sysctl")
        .args(["-n", "hw.memsize"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let raw = std::str::from_utf8(&output.stdout).ok()?.trim();
    let bytes: u64 = raw.parse().ok()?;
    Some(round_tenth(bytes as f64 / (1024.0 * 1024.0 * 1024.0)))
}

#[cfg(not(any(target_os = "linux", target_os = "android", target_os = "macos")))]
fn detect_total_ram_gb() -> Option<f64> {
    None
}

#[allow(dead_code)]
fn parse_proc_meminfo_gb(contents: &str) -> Option<f64> {
    for line in contents.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            let kb_str = rest.split_whitespace().next()?;
            let kb: f64 = kb_str.parse().ok()?;
            return Some(round_tenth(kb / (1024.0 * 1024.0)));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_meminfo_and_recommends_late_2026_models() {
        let sample = "MemTotal:       32891392 kB\nMemFree:        12345678 kB\n";
        let gb = parse_proc_meminfo_gb(sample).expect("parse meminfo");
        assert!((gb - 31.4).abs() < 0.2);

        assert_eq!(recommend_models_for_ram(4.0).0, "edge");
        assert!(recommend_models_for_ram(4.0).1.contains("Gemma 4 E2B"));
        assert_eq!(recommend_models_for_ram(12.0).0, "compact");
        assert!(recommend_models_for_ram(12.0).1.contains("Gemma 4 E4B"));
        assert_eq!(recommend_models_for_ram(24.0).0, "standard");
        assert!(recommend_models_for_ram(24.0).1.contains("Qwen3.5-4B"));
        assert_eq!(recommend_models_for_ram(32.0).0, "pro");
        assert!(recommend_models_for_ram(32.0).1.contains("Qwen3.5-35B-A3B"));
        assert_eq!(recommend_models_for_ram(128.0).0, "workstation");
        assert!(recommend_models_for_ram(128.0).1.contains("Qwen3.5-122B-A10B"));

        let profile = detect_hardware_profile();
        assert!(!profile.os.is_empty());
        assert!(!profile.arch.is_empty());
        assert!(profile.cpu_cores >= 1);
        assert!(profile.total_ram_gb >= 1.0);
    }
}
