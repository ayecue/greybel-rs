use std::fmt::Write as _;
use std::time::Duration;

use greyhack_terminal_video::FrameLog;

/// Interpreter work per frame of a simulated run and the Grey Hack time it suggests per measured workload.
pub struct GameEstimate {
    median: Duration,
    percentile_90: Duration,
    max: Duration,
    max_frame: (usize, Duration),
    frame_count: usize,
}

struct Workload {
    name: &'static str,
    min_factor: f64,
    max_factor: f64,
}

impl GameEstimate {
    const WORKLOADS: [Workload; 5] = [
        Workload {
            name: "String building",
            min_factor: 62.0,
            max_factor: 72.0,
        },
        Workload {
            name: "List/map access",
            min_factor: 79.0,
            max_factor: 82.0,
        },
        Workload {
            name: "Drawing one frame of a raycast 3D game",
            min_factor: 94.0,
            max_factor: 99.0,
        },
        Workload {
            name: "Numeric loop",
            min_factor: 202.0,
            max_factor: 218.0,
        },
        Workload {
            name: "Recursive calls",
            min_factor: 236.0,
            max_factor: 254.0,
        },
    ];

    /// The program's first frame is left out: it also carries compilation and setup before the first output.
    pub fn new(frames: &FrameLog) -> Option<Self> {
        let mut work_times: Vec<(Duration, usize, Duration)> = frames
            .list_from(2)
            .into_iter()
            .filter_map(|(number, frame)| Some((frame.work_time?, number, frame.time)))
            .collect();

        if work_times.is_empty() {
            return None;
        }

        work_times.sort_unstable_by_key(|&(work_time, ..)| work_time);

        let (max, max_number, max_time) = work_times[work_times.len() - 1];

        Some(Self {
            median: work_times[work_times.len() / 2].0,
            percentile_90: work_times[(work_times.len() * 9).div_ceil(10) - 1].0,
            max,
            max_frame: (max_number, max_time),
            frame_count: work_times.len(),
        })
    }

    pub fn format_multipliers() -> String {
        let mut text = format!(
            "\nGrey Hack slowdown measured per workload (simulated time × factor; not a game measurement):{}",
            Self::format_build_note()
        );

        for workload in &Self::WORKLOADS {
            let _ = write!(
                text,
                "\n  {}: {}–{}×",
                workload.name, workload.min_factor, workload.max_factor
            );
        }

        text
    }

    pub fn format(&self) -> String {
        let (max_number, max_time) = self.max_frame;
        let mut text = format!(
            "\nWork per frame (interpreter time without `wait`, input and other awaited calls), {} frames after the \
             first: median {:.2} ms, 90th percentile {:.2} ms, max {:.2} ms (frame #{max_number}, shown at {:.2} s; \
             a frame after loading or setup also carries that work).\nGrey Hack estimate per frame, simulated work × \
             the slowdown measured for each workload (not a game measurement):",
            self.frame_count,
            Self::to_milliseconds(self.median),
            Self::to_milliseconds(self.percentile_90),
            Self::to_milliseconds(self.max),
            max_time.as_secs_f64()
        );

        text.push_str(Self::format_build_note());

        for workload in &Self::WORKLOADS {
            let _ = write!(
                text,
                "\n  {} ({}–{}×): median {:.1}–{:.1} ms, 90th percentile {:.1}–{:.1} ms, max {:.1}–{:.1} ms",
                workload.name,
                workload.min_factor,
                workload.max_factor,
                Self::to_milliseconds(self.median) * workload.min_factor,
                Self::to_milliseconds(self.median) * workload.max_factor,
                Self::to_milliseconds(self.percentile_90) * workload.min_factor,
                Self::to_milliseconds(self.percentile_90) * workload.max_factor,
                Self::to_milliseconds(self.max) * workload.min_factor,
                Self::to_milliseconds(self.max) * workload.max_factor,
            );
        }

        text
    }

    /// The factors compare Grey Hack with an optimized simulator; unoptimized builds run about 16 times slower.
    fn format_build_note() -> &'static str {
        if cfg!(debug_assertions) {
            "\n  This is a debug build of Greybel: its simulated times are about 16 times those of a release build, \
             so these estimates overstate Grey Hack time."
        } else {
            ""
        }
    }

    fn to_milliseconds(duration: Duration) -> f64 {
        duration.as_secs_f64() * 1000.0
    }
}
