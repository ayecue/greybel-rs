use std::fmt::Write as _;
use std::time::Duration;

use greyhack_terminal_video::FrameLog;

#[derive(Debug, Clone, Copy)]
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
    /// Measured in Grey Hack with program-timed frames: a Doom-style canvas game took 115 ms unprofiled, 150 ms with
    /// function profiling and 166 ms with line profiling too; a canvas column loop took 40, 57 and 60 ms.
    pub const PROFILE_COST_NOTE: &str = "\nProfiling makes this run about 30–40% slower than without `performance` (45–50% \
                                      with `line_profile`), as measured in Grey Hack on canvas programs; measure frame \
                                      times without it.";
    const WORKLOADS: [Workload; 6] = [
        Workload {
            name: "String building",
            min_factor: 31.0,
            max_factor: 51.0,
        },
        Workload {
            name: "List/map access",
            min_factor: 42.0,
            max_factor: 46.0,
        },
        Workload {
            name: "Drawing one frame of a raycast 3D game",
            min_factor: 40.0,
            max_factor: 45.0,
        },
        Workload {
            name: "Drawing one frame of a raycast 3D game on a terminal extension canvas",
            min_factor: 13.0,
            max_factor: 20.0,
        },
        Workload {
            name: "Numeric loop",
            min_factor: 110.0,
            max_factor: 129.0,
        },
        Workload {
            name: "Recursive calls",
            min_factor: 43.0,
            max_factor: 59.0,
        },
    ];
    const WORKLOAD_NOTE: &str = "\n  The ratio depends on what the code spends its time on: built-in calls such as `join`, `split` and \
                                 slicing cost relatively less in Grey Hack, so a program dominated by them runs faster \
                                 than these lines (one raycaster measured 8×). `in_game: true` measures the real time.";

    /// The program's first frame is excluded: it also carries compilation and setup before the first output.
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

    /// Grey Hack sends output at most every 200 ms or at a `wait`, so one terminal update can carry several of the
    /// program's frames.
    pub fn format_game_work(&self) -> String {
        let (max_number, max_time) = self.max_frame;

        format!(
            "\nWork per terminal update measured in Grey Hack (time the game ran the program since the previous update, \
             without `wait`, input and other awaited calls), {} updates after the first: median {:.2} ms, 90th \
             percentile {:.2} ms, max {:.2} ms (update #{max_number}, at {:.2} s). Grey Hack sends output at most \
             every 200 ms or at a `wait`, so an update carries every frame the program printed since the previous one.",
            self.frame_count,
            Self::to_milliseconds(self.median),
            Self::to_milliseconds(self.percentile_90),
            Self::to_milliseconds(self.max),
            max_time.as_secs_f64(),
        )
    }

    /// The full estimate's work line and one estimate line, for a server that can run the program in the game.
    pub fn format_brief(&self) -> String {
        let (max_number, max_time) = self.max_frame;
        let median = Self::to_milliseconds(self.median);
        let (min_factor, max_factor) = Self::factor_range();

        format!(
            "\nWork per frame (interpreter time without `wait`, input and other awaited calls), {} frames after the \
             first: median {median:.2} ms, 90th percentile {:.2} ms, max {:.2} ms (frame #{max_number}, shown at \
             {:.2} s).\nGrey Hack estimate per frame: median {:.1}–{:.1} ms (simulated work × {min_factor}–{max_factor} \
             by workload{}); the game is available, so `in_game: true` measures it.",
            self.frame_count,
            Self::to_milliseconds(self.percentile_90),
            Self::to_milliseconds(self.max),
            max_time.as_secs_f64(),
            median * min_factor,
            median * max_factor,
            Self::format_brief_build_note()
        )
    }

    pub fn format_multipliers_brief() -> String {
        let (min_factor, max_factor) = Self::factor_range();

        format!(
            "\nGrey Hack runs this about {min_factor}–{max_factor} times slower than the simulator, by workload{}; the \
             game is available, so `in_game: true` measures it.",
            Self::format_brief_build_note()
        )
    }

    pub fn format_time_estimate_brief(time: Duration) -> String {
        let microseconds = time.as_secs_f64() * 1_000_000.0;
        let (min_factor, max_factor) = Self::factor_range();

        format!(
            "\nGrey Hack estimate per iteration: {:.2}–{:.2} µs (simulated time × {min_factor}–{max_factor} by \
             workload{}); the game is available, so `in_game: true` measures it.",
            microseconds * min_factor,
            microseconds * max_factor,
            Self::format_brief_build_note()
        )
    }

    /// The lowest and highest slowdown of any workload.
    fn factor_range() -> (f64, f64) {
        Self::WORKLOADS
            .iter()
            .fold((f64::MAX, 0.0), |(low, high), workload| {
                (low.min(workload.min_factor), high.max(workload.max_factor))
            })
    }

    fn format_brief_build_note() -> &'static str {
        if cfg!(debug_assertions) {
            "; this debug build of Greybel overstates it about 16 times"
        } else {
            ""
        }
    }

    pub fn format_multipliers() -> String {
        let mut text = format!(
            "\nGrey Hack slowdown measured per workload (simulated time × factor; not a game measurement):{}{}",
            Self::WORKLOAD_NOTE,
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
             the slowdown measured for each workload (not a game measurement):{}",
            self.frame_count,
            Self::to_milliseconds(self.median),
            Self::to_milliseconds(self.percentile_90),
            Self::to_milliseconds(self.max),
            max_time.as_secs_f64(),
            Self::WORKLOAD_NOTE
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

    pub fn format_time_estimates(time: Duration) -> String {
        let microseconds = time.as_secs_f64() * 1_000_000.0;
        let mut text = Self::format_build_note().to_owned();

        for workload in &Self::WORKLOADS {
            let _ = write!(
                text,
                "\n  {} ({}–{}×): {:.2}–{:.2} µs",
                workload.name,
                workload.min_factor,
                workload.max_factor,
                microseconds * workload.min_factor,
                microseconds * workload.max_factor,
            );
        }

        text
    }

    fn format_build_note() -> &'static str {
        if cfg!(debug_assertions) {
            "\n  This is a debug build of Greybel: its simulated times are about 16 times those of a release build, \
             so these estimates overstate Grey Hack time."
        } else {
            ""
        }
    }

    /// Median, 90th percentile and maximum work per frame.
    pub const fn figures(&self) -> [Duration; 3] {
        [self.median, self.percentile_90, self.max]
    }

    pub(super) fn to_milliseconds(duration: Duration) -> f64 {
        duration.as_secs_f64() * 1000.0
    }
}
