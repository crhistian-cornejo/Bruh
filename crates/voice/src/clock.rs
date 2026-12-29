use std::sync::LazyLock;
use std::time::Instant;

static START: LazyLock<Instant> = LazyLock::new(Instant::now);

/// Seconds that only go forward. The meters, the drawing and the waits all use this clock.
pub fn now() -> f64 {
    // A little ahead of zero, so that "long ago" can be written as zero.
    START.elapsed().as_secs_f64() + 1000.0
}
