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
    basis: EstimateBasis,
}

/// Which measured slowdown the estimate applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EstimateBasis {
    Scene,
    /// The frames' median output in UTF-16 units.
    TextFrames(usize),
    Workloads,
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
    /// A frame of at least this many UTF-16 units at median redraws about a terminal of text (24 lines of 100
    /// characters at 1000 × 600 pixels), so the program draws text frames.
    const TEXT_FRAME_UNITS: usize = 2_000;
    /// Grey Hack's work per update over a release simulator's work per frame, both with `performance` and one frame
    /// per update, in 30 interleaved rounds on an M5 Max with a load average of 3 to 6 (2026-12-05). The ranges use the
    /// rounds whose simulated time was within 1.25× of the workload's fastest (14, 14 and 11 of 30): on the slower of
    /// its core types the simulator ran 2–3× slower while the game's times stayed within 15%. Raycaster, 100 × 36
    /// cells: simulated 3.6–4.1 ms, game 110–125 ms. Floor, 120 × 36 characters: 1.1–1.3 ms and 34–47 ms. Interface,
    /// 120 lines: 0.37–0.41 ms and 6.5–8.0 ms.
    const TEXT_WORKLOADS: [Workload; 3] = [
        Workload {
            name: "a raycaster building per-column strings with `join`",
            min_factor: 29.0,
            max_factor: 34.0,
        },
        Workload {
            name: "a per-pixel floor loop with string indexing",
            min_factor: 29.0,
            max_factor: 37.0,
        },
        Workload {
            name: "a text interface frame",
            min_factor: 16.0,
            max_factor: 18.0,
        },
    ];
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

        let (max, max_frame, max_time) = work_times[work_times.len() - 1];

        Some(Self {
            median: work_times[work_times.len() / 2].0,
            percentile_90: work_times[(work_times.len() * 9).div_ceil(10) - 1].0,
            max,
            max_frame: (max_frame, max_time),
            frame_count: work_times.len(),
            basis: Self::select_basis(frames),
        })
    }

    fn select_basis(frames: &FrameLog) -> EstimateBasis {
        if frames.frames().iter().any(|frame| frame.show_count > 0) {
            return EstimateBasis::Scene;
        }

        let mut units: Vec<usize> = frames
            .list_from(2)
            .into_iter()
            .map(|(_, frame)| frame.units)
            .collect();

        units.sort_unstable();

        match units.get(units.len() / 2) {
            Some(&median) if median >= Self::TEXT_FRAME_UNITS => EstimateBasis::TextFrames(median),
            _ => EstimateBasis::Workloads,
        }
    }

    /// Grey Hack sends output at most every 200 ms or at a `wait`, so one terminal update can carry several of the
    /// program's frames.
    pub fn format_game_work(&self) -> String {
        let (max_frame, max_time) = self.max_frame;

        format!(
            "\nWork per terminal update measured in Grey Hack (time the game ran the program since the previous update, \
             without `wait`, input and other awaited calls), {} updates after the first: median {:.2} ms, 90th \
             percentile {:.2} ms, max {:.2} ms (update #{max_frame}, at {:.2} s). Grey Hack sends output at most \
             every 200 ms or at a `wait`, so an update carries every frame the program printed since the previous one.",
            self.frame_count,
            Self::to_milliseconds(self.median),
            Self::to_milliseconds(self.percentile_90),
            Self::to_milliseconds(self.max),
            max_time.as_secs_f64(),
        )
    }

    pub fn format_brief(&self) -> String {
        let (max_frame, max_time) = self.max_frame;
        let median = Self::to_milliseconds(self.median);
        let (min_factor, max_factor) = self.select_factor_range();
        let basis = match self.basis {
            EstimateBasis::Scene => "measured on programs that draw with greybel:scene".to_owned(),
            EstimateBasis::TextFrames(units) => format!(
                "measured on programs that draw rich-text frames, as this one's frames print a median {units} \
                 characters without greybel:scene"
            ),
            EstimateBasis::Workloads => "by workload".to_owned(),
        };

        format!(
            "\nWork per frame (interpreter time without `wait`, input and other awaited calls), {} frames after the \
             first: median {median:.2} ms, 90th percentile {:.2} ms, max {:.2} ms (frame #{max_frame}, shown at \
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

    fn select_factor_range(&self) -> (f64, f64) {
        match self.basis {
            EstimateBasis::Scene => (
                Self::SCENE_WORKLOAD.min_factor,
                Self::SCENE_WORKLOAD.max_factor,
            ),
            EstimateBasis::TextFrames(_) => Self::combine_ranges(&Self::TEXT_WORKLOADS),
            EstimateBasis::Workloads => Self::factor_range(),
        }
    }

    fn factor_range() -> (f64, f64) {
        Self::combine_ranges(&Self::WORKLOADS)
    }

    fn combine_ranges(workloads: &[Workload]) -> (f64, f64) {
        workloads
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
        match self.basis {
            EstimateBasis::Scene => return self.format_scene(),
            EstimateBasis::TextFrames(units) => return self.format_text_frames(units),
            EstimateBasis::Workloads => {}
        }

        let (max_frame, max_time) = self.max_frame;
        let mut text = format!(
            "\nWork per frame (interpreter time without `wait`, input and other awaited calls), {} frames after the \
             first: median {:.2} ms, 90th percentile {:.2} ms, max {:.2} ms (frame #{max_frame}, shown at {:.2} s; \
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
        let (max_frame, max_time) = self.max_frame;
        let workload = &Self::SCENE_WORKLOAD;
        let [median, percentile_90, max] =
            [self.median, self.percentile_90, self.max].map(Self::to_milliseconds);

        format!(
            "\nWork per frame (interpreter time without `wait`, input and other awaited calls), {} frames after the \
             first: median {median:.2} ms, 90th percentile {percentile_90:.2} ms, max {max:.2} ms (frame #{max_frame}, \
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

    /// A text-drawing program's estimate, from the slowdown measured on rich-text frame programs alone, since other
    /// workloads' ranges span 13–129×.
    fn format_text_frames(&self, units: usize) -> String {
        let (max_frame, max_time) = self.max_frame;
        let (min_factor, max_factor) = Self::combine_ranges(&Self::TEXT_WORKLOADS);
        let [median, percentile_90, max] =
            [self.median, self.percentile_90, self.max].map(Self::to_milliseconds);
        let workloads = Self::TEXT_WORKLOADS
            .iter()
            .map(|workload| {
                format!(
                    "{} {}–{}×",
                    workload.name, workload.min_factor, workload.max_factor
                )
            })
            .collect::<Vec<_>>()
            .join(", ");

        format!(
            "\nWork per frame (interpreter time without `wait`, input and other awaited calls), {} frames after the \
             first: median {median:.2} ms, 90th percentile {percentile_90:.2} ms, max {max:.2} ms (frame #{max_frame}, \
             shown at {:.2} s; a frame after loading or setup also carries that work).\nGrey Hack estimate per frame, \
             simulated work × the slowdown measured on programs that draw rich-text frames ({min_factor}–{max_factor}×; \
             not a game measurement), applied because the frames print a median {units} characters without \
             greybel:scene: median {:.1}–{:.1} ms, 90th percentile {:.1}–{:.1} ms, max {:.1}–{:.1} ms.\n  Measured \
             per workload: {workloads}. The simulator's own time varies with the processor core it runs on (2–3× \
             between an M5 Max's core types), which changes this estimate as much; `repeat` shows that spread.{}",
            self.frame_count,
            max_time.as_secs_f64(),
            median * min_factor,
            median * max_factor,
            percentile_90 * min_factor,
            percentile_90 * max_factor,
            max * min_factor,
            max * max_factor,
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

    pub const fn figures(&self) -> [Duration; 3] {
        [self.median, self.percentile_90, self.max]
    }

    pub(super) fn to_milliseconds(duration: Duration) -> f64 {
        duration.as_secs_f64() * 1000.0
    }
}
