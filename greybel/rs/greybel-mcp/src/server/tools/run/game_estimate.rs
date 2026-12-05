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
    /// The program drew with `greybel:scene`: a frame had a `Show` command.
    is_scene: bool,
}

struct Workload {
    name: &'static str,
    min_factor: f64,
    max_factor: f64,
}

impl GameEstimate {
    /// Measured in Grey Hack with program-timed frames: a Doom-style column-drawing game took 115 ms unprofiled, 150 ms with
    /// function profiling and 166 ms with line profiling too; a column loop took 40, 57 and 60 ms.
    pub const PROFILE_COST_NOTE: &str = "\nProfiling makes this run about 30–40% slower than without `performance` (45–50% \
                                      with `line_profile`), as measured in Grey Hack on drawing programs; measure frame \
                                      times without it.";
    /// Grey Hack's work per update over a release simulator's work per frame, both with `performance`, in 24 runs on an
    /// 18-core machine with a load average of 7 to 14: 200 sprites placed in one batch per frame 18–25×, 60 turning
    /// meshes 13–26×, and Doom 33 walking through its level (a `Level` of walls, planes and billboards) 12–24×.
    const SCENE_WORKLOAD: Workload = Workload {
        name: "Drawing frames with greybel:scene",
        min_factor: 12.0,
        max_factor: 26.0,
    };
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
            name: "Drawing one frame of a raycast 3D game with terminal-extension image columns",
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
            is_scene: frames.frames().iter().any(|frame| frame.show_count > 0),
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
        let (min_factor, max_factor) = self.select_factor_range();
        let basis = if self.is_scene {
            "measured on programs that draw with greybel:scene"
        } else {
            "by workload"
        };

        format!(
            "\nWork per frame (interpreter time without `wait`, input and other awaited calls), {} frames after the \
             first: median {median:.2} ms, 90th percentile {:.2} ms, max {:.2} ms (frame #{max_number}, shown at \
             {:.2} s).\nGrey Hack estimate per frame: median {:.1}–{:.1} ms (simulated work × {min_factor}–{max_factor} \
             {basis}{}); the game is available, so `in_game: true` measures it.",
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

    /// The slowdown of scene programs for one, else the lowest and highest of any workload.
    fn select_factor_range(&self) -> (f64, f64) {
        if self.is_scene {
            (
                Self::SCENE_WORKLOAD.min_factor,
                Self::SCENE_WORKLOAD.max_factor,
            )
        } else {
            Self::factor_range()
        }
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
        if self.is_scene {
            return self.format_scene();
        }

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

    /// A scene program's estimate, from the slowdown measured on scene programs alone: their work is mostly building
    /// command lines, which other workloads' ranges don't describe.
    fn format_scene(&self) -> String {
        let (max_number, max_time) = self.max_frame;
        let workload = &Self::SCENE_WORKLOAD;
        let [median, percentile_90, max] =
            [self.median, self.percentile_90, self.max].map(Self::to_milliseconds);

        format!(
            "\nWork per frame (interpreter time without `wait`, input and other awaited calls), {} frames after the \
             first: median {median:.2} ms, 90th percentile {percentile_90:.2} ms, max {max:.2} ms (frame #{max_number}, \
             shown at {:.2} s; a frame after loading or setup also carries that work).\nGrey Hack estimate per frame, \
             simulated work × the slowdown measured on programs that draw with greybel:scene ({}–{}×; not a game \
             measurement): median {:.1}–{:.1} ms, 90th percentile {:.1}–{:.1} ms, max {:.1}–{:.1} ms.{}",
            self.frame_count,
            max_time.as_secs_f64(),
            workload.min_factor,
            workload.max_factor,
            median * workload.min_factor,
            median * workload.max_factor,
            percentile_90 * workload.min_factor,
            percentile_90 * workload.max_factor,
            max * workload.min_factor,
            max * workload.max_factor,
            Self::format_build_note(),
        )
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
