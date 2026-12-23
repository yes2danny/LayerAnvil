//! A private, lazy pool. Never resize Rayon's global pool in a Python host.
use rayon::{ThreadPool, ThreadPoolBuilder};
use std::sync::OnceLock;

static LIMIT: OnceLock<usize> = OnceLock::new();
static POOL: OnceLock<Option<ThreadPool>> = OnceLock::new();

fn choose(available: usize, requested: Option<usize>) -> usize {
    // Keep headroom for the UI and other native libraries. Very large hosts
    // get diminishing returns on the studio's 250k-face maximum.
    let automatic = if available <= 2 {
        available
    } else {
        available.div_ceil(2)
    };
    requested
        .filter(|n| *n > 0)
        .unwrap_or(automatic)
        .clamp(1, available.clamp(1, 16))
}

pub fn limit(affinity: Option<usize>) -> usize {
    *LIMIT.get_or_init(|| {
        let available = std::thread::available_parallelism().map_or(1, usize::from);
        let requested = std::env::var("LAYERANVIL_THREADS")
            .ok()
            .and_then(|s| s.parse().ok());
        choose(available.min(affinity.unwrap_or(available)), requested)
    })
}

pub fn pool(work: usize, threshold: usize) -> Option<&'static ThreadPool> {
    if work < threshold || limit(None) == 1 {
        return None;
    }
    POOL.get_or_init(|| {
        ThreadPoolBuilder::new()
            .num_threads(limit(None))
            .thread_name(|i| format!("LayerAnvil-{i}"))
            .build()
            .ok()
    })
    .as_ref()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn respects_available_cpus_and_caps() {
        for (cpus, expected) in [(1, 1), (2, 2), (4, 2), (8, 4), (16, 8), (128, 16)] {
            assert_eq!(choose(cpus, None), expected);
            assert_eq!(choose(cpus, Some(0)), expected);
            assert_eq!(choose(cpus, Some(1)), 1);
            assert_eq!(choose(cpus, Some(999)), cpus.min(16));
        }
        assert!(pool(1, 2).is_none());
    }
}
