//! Pure movement & frame analytics helpers (no OS/rendering dependencies).

pub use crate::core::constants::analytics::SAMPLE_COUNT;

pub struct FrameMetrics {
    samples_ms: [f32; SAMPLE_COUNT],
    head: usize,
    filled: bool,
    pub last_fps: f32,
    pub last_ms: f32,
    pub avg_ms: f32,
    pub max_ms: f32,
}

impl FrameMetrics {
    pub const fn new() -> Self {
        Self {
            samples_ms: [0.0; SAMPLE_COUNT],
            head: 0,
            filled: false,
            last_fps: 0.0,
            last_ms: 0.0,
            avg_ms: 0.0,
            max_ms: 0.0,
        }
    }

    pub fn push_dt(&mut self, dt_secs: f32) {
        let clamped = dt_secs.clamp(1.0 / 2000.0, 0.5);
        let ms = clamped * 1000.0;
        self.last_ms = ms;
        self.last_fps = 1.0 / clamped;

        self.samples_ms[self.head] = ms;
        self.head = (self.head + 1) % SAMPLE_COUNT;
        if self.head == 0 {
            self.filled = true;
        }

        let len = if self.filled { SAMPLE_COUNT } else { self.head };
        if len == 0 {
            return;
        }

        let mut sum = 0.0;
        let mut max_v = 0.0_f32;
        for &v in &self.samples_ms[..len] {
            sum += v;
            if v > max_v {
                max_v = v;
            }
        }
        self.avg_ms = sum / (len as f32);
        self.max_ms = max_v;
    }

    /// Returns samples in chronological order (oldest first) for sparkline rendering.
    #[allow(dead_code)]
    pub fn ordered_samples(&self, out: &mut [f32; SAMPLE_COUNT]) -> usize {
        if !self.filled {
            out[..self.head].copy_from_slice(&self.samples_ms[..self.head]);
            return self.head;
        }
        let tail = SAMPLE_COUNT - self.head;
        out[..tail].copy_from_slice(&self.samples_ms[self.head..]);
        out[tail..].copy_from_slice(&self.samples_ms[..self.head]);
        SAMPLE_COUNT
    }
}

impl Default for FrameMetrics {
    fn default() -> Self {
        Self::new()
    }
}
