use std::fmt::Write as _;
use std::time::Duration;

use greybel_terminal_extension::CanvasScene;
use greyhack_terminal_text::RgbaImage;
use text_mesh_core::TerminalOutput;

#[derive(Debug, Clone, Default)]
pub struct Frame {
    /// Time since the program started.
    pub time: Duration,
    pub rich_lines: Vec<String>,
    /// UTF-16 units printed in the batch, tags included, as Grey Hack counts them.
    pub units: usize,
    pub prints: usize,
    pub has_replace: bool,
    /// Prints of the batch that replace the terminal's text, each a frame of a rich-text program.
    pub replace_count: usize,
    /// Canvas `show` commands of the batch, each a frame of a canvas program.
    pub show_count: usize,
    /// Interpreter time since the previous frame without awaited calls; absent when the runtime doesn't report it.
    pub work_time: Option<Duration>,
    /// Grey Hack's image; absent uses the simulator renderer.
    pub image: Option<RgbaImage>,
    pub canvas_scene: CanvasScene,
}

impl Frame {
    pub fn from_png(time: Duration, units: usize, png: &[u8]) -> Result<Self, png::DecodingError> {
        Ok(Self {
            time,
            rich_lines: Vec::new(),
            units,
            prints: 0,
            has_replace: false,
            replace_count: 0,
            show_count: 0,
            work_time: None,
            image: Some(RgbaImage::decode_png(png)?),
            canvas_scene: CanvasScene::default(),
        })
    }
}

#[derive(Debug, Default)]
pub struct FrameLog {
    frames: Vec<Frame>,
    drop_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FrameSelection {
    /// This many frames spread evenly over the log, the first and the last included.
    Count(usize),
    /// The latest frame at each multiple of the interval.
    Interval(Duration),
    /// The frame on screen at each time since the program started.
    Times(Vec<Duration>),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FrameWindow {
    pub from: Option<Duration>,
    pub to: Option<Duration>,
}

impl FrameWindow {
    pub const fn is_open(&self) -> bool {
        self.from.is_none() && self.to.is_none()
    }

    pub fn filter<'a>(&self, frames: &[(usize, &'a Frame)]) -> Vec<(usize, &'a Frame)> {
        frames
            .iter()
            .filter(|(_, frame)| {
                self.from.is_none_or(|from| frame.time >= from)
                    && self.to.is_none_or(|to| frame.time <= to)
            })
            .copied()
            .collect()
    }

    pub fn format(&self) -> String {
        match (self.from, self.to) {
            (Some(from), Some(to)) => format!(
                " recorded from {:.2} s to {:.2} s",
                from.as_secs_f64(),
                to.as_secs_f64()
            ),
            (Some(from), None) => format!(" recorded from {:.2} s", from.as_secs_f64()),
            (None, Some(to)) => format!(" recorded until {:.2} s", to.as_secs_f64()),
            (None, None) => String::new(),
        }
    }
}

impl FrameLog {
    const BATCH_LIMIT: usize = 160_000;
    pub const FRAME_LIMIT: usize = 2000;
    /// Program frames per terminal update above which most of them are never seen.
    const FRAME_PER_UPDATE_LIMIT: usize = 2;
    /// Tag characters below Grey Hack's per-line limit at which a printed line counts as close to it.
    const TAG_MARGIN: usize = 32;

    /// A note when a program drew far more frames than the terminal updated in `duration`: each update shows only its
    /// last frame. `None` up to `FRAME_PER_UPDATE_LIMIT` frames per update.
    pub fn describe_unseen_frames(
        frame_count: usize,
        kind: &str,
        update_count: usize,
        duration: Duration,
    ) -> Option<String> {
        if update_count < 2 || frame_count <= Self::FRAME_PER_UPDATE_LIMIT * update_count {
            return None;
        }

        let seconds = duration.as_secs_f64();

        Some(format!(
            "The program drew {frame_count} {kind} in {seconds:.2} s, but the terminal updated {update_count} times \
             ({:.1} a second), so most frames are never seen; wait for the next tic before drawing the next frame.",
            f64::from(u32::try_from(update_count).unwrap_or(u32::MAX)) / seconds.max(0.001)
        ))
    }

    pub fn record(&mut self, frame: Frame) {
        if self.frames.len() == Self::FRAME_LIMIT {
            self.frames.remove(0);
            self.drop_count += 1;
        }

        self.frames.push(frame);
    }

    pub fn frames(&self) -> &[Frame] {
        &self.frames
    }

    pub fn attach_image(&mut self, number: usize, image: RgbaImage) {
        if let Some(frame) = number
            .checked_sub(self.drop_count + 1)
            .and_then(|index| self.frames.get_mut(index))
        {
            frame.image = Some(image);
        }
    }

    /// The frames numbered from `first` that images can show: with any Grey Hack image only frames that have one,
    /// since the game draws images of some frames, else every frame.
    pub fn list_images_from(&self, first: usize) -> Vec<(usize, &Frame)> {
        let frames = self.list_from(first);

        if frames.iter().any(|(_, frame)| frame.image.is_some()) {
            frames
                .into_iter()
                .filter(|(_, frame)| frame.image.is_some())
                .collect()
        } else {
            frames
        }
    }

    pub fn describe_image_coverage(&self) -> Option<String> {
        let image_count = self
            .frames
            .iter()
            .filter(|frame| frame.image.is_some())
            .count();

        (image_count > 0 && image_count < self.frames.len()).then(|| {
            format!(
                "Grey Hack's screenshots cover {image_count} of {} frames, which is not a frame rate: the terminal \
                 draws once per game frame, and the program printed {} frames while it was still drawing the previous \
                 one, so only the later frame was drawn and captured. Large frames lengthen Grey Hack's drawing. Frame \
                 times and output cover every frame.",
                self.frames.len(),
                self.frames.len() - image_count
            )
        })
    }

    pub const fn next_number(&self) -> usize {
        self.drop_count + self.frames.len() + 1
    }

    pub fn list_from(&self, first: usize) -> Vec<(usize, &Frame)> {
        self.frames
            .iter()
            .enumerate()
            .map(|(index, frame)| (self.drop_count + index + 1, frame))
            .filter(|(number, _)| *number >= first)
            .collect()
    }

    fn format_line_limits(&self) -> String {
        let first = self.drop_count + 1;
        let mut widest = (0, first, 1);
        let mut most_tags = (0, first, 1);
        let mut near_limit = Vec::new();

        for (index, frame) in self.frames.iter().enumerate() {
            let number = self.drop_count + index + 1;

            for (line_index, units) in frame
                .rich_lines
                .iter()
                .flat_map(|line| TerminalOutput::new(line).measure_lines())
                .enumerate()
            {
                let line = line_index + 1;

                if units.visible > widest.0 {
                    widest = (units.visible, number, line);
                }

                if units.tags > most_tags.0 {
                    most_tags = (units.tags, number, line);
                }

                if (TerminalOutput::TAG_UNIT_LIMIT - Self::TAG_MARGIN
                    ..=TerminalOutput::TAG_UNIT_LIMIT)
                    .contains(&units.tags)
                {
                    near_limit.push((number, line));
                }
            }
        }

        let mut text = format!(
            "\nPrinted lines over all frames: at most {} visible characters (of {}, frame {} line {}) and {} tag \
             characters (of {}, frame {} line {}); Grey Hack splits a line past either limit.",
            widest.0,
            TerminalOutput::VISIBLE_UNIT_LIMIT,
            widest.1,
            widest.2,
            most_tags.0,
            TerminalOutput::TAG_UNIT_LIMIT,
            most_tags.1,
            most_tags.2
        );

        if let Some(&(frame, line)) = near_limit.first() {
            let _ = write!(
                text,
                "\n{} printed lines are within {} tag characters of the limit, the first frame {frame} line {line}; \
                 a slightly busier frame splits them.",
                near_limit.len(),
                Self::TAG_MARGIN
            );
        }

        text
    }

    fn describe_frame_excess(&self) -> Option<String> {
        let duration = self.frames.last()?.time;
        let show_count: usize = self.frames.iter().map(|frame| frame.show_count).sum();
        let replace_count: usize = self.frames.iter().map(|frame| frame.replace_count).sum();
        let (count, kind) = if show_count > 0 {
            (show_count, "canvas frames (`show` commands)")
        } else {
            (replace_count, "replacing prints")
        };

        Self::describe_unseen_frames(count, kind, self.frames.len(), duration)
    }

    pub fn format_statistics(&self) -> String {
        self.format_statistics_with("Frames", "frame")
    }

    pub fn format_terminal_update_statistics(&self) -> String {
        self.format_statistics_with("Terminal updates", "terminal update")
    }

    fn format_statistics_with(&self, title: &str, unit: &str) -> String {
        let Some(last) = self.frames.last() else {
            return format!("{title}: none; the program sent no output.");
        };
        let mut text = format!(
            "{title}: {} in {:.2} s",
            self.next_number() - 1,
            last.time.as_secs_f64()
        );
        let intervals: Vec<(usize, Duration)> = self
            .frames
            .windows(2)
            .enumerate()
            .map(|(index, pair)| {
                (
                    self.drop_count + index + 2,
                    pair[1].time.saturating_sub(pair[0].time),
                )
            })
            .collect();

        if let Some(&(number, longest)) = intervals.iter().max_by_key(|(_, interval)| *interval) {
            let mut durations: Vec<Duration> =
                intervals.iter().map(|(_, interval)| *interval).collect();

            durations.sort_unstable();

            let _ = write!(
                text,
                "; interval median {:.3} s, max {:.3} s before {unit} {number} at {:.2} s",
                durations[durations.len() / 2].as_secs_f64(),
                longest.as_secs_f64(),
                self.frames[number - self.drop_count - 1].time.as_secs_f64()
            );
        }

        let mut units: Vec<usize> = self.frames.iter().map(|frame| frame.units).collect();

        units.sort_unstable();

        let _ = write!(
            text,
            ".\nOutput per {unit}: median {} characters, max {}; Grey Hack keeps {} per batch.",
            units[units.len() / 2],
            units[units.len() - 1],
            Self::BATCH_LIMIT
        );

        text.push_str(&self.format_line_limits());

        // A final batch can include diagnostics after its frame, which aren't frame construction prints.
        let print_counts: Vec<usize> = self
            .frames
            .iter()
            .take(self.frames.len() - 1)
            .filter(|frame| frame.has_replace && frame.replace_count <= 1 && frame.prints > 1)
            .map(|frame| frame.prints)
            .collect();

        if let Some(note) = self.describe_frame_excess() {
            text.push('\n');
            text.push_str(&note);
        }

        if !print_counts.is_empty() {
            let min = print_counts.iter().min().expect("a print count");
            let max = print_counts.iter().max().expect("a print count");
            let count = if min == max {
                min.to_string()
            } else {
                format!("{min} to {max}")
            };

            let _ = write!(
                text,
                "\nFrame drawing: {count} prints after a replace per frame. Grey Hack sends output every 200 ms \
                 and may show the frame half drawn between these prints; join the rows into one string and print it \
                 once."
            );
        }

        if self.drop_count > 0 {
            let _ = write!(
                text,
                "\nOnly the last {} frames are kept; {} earlier ones are left out.",
                self.frames.len(),
                self.drop_count
            );
        }

        text
    }
}

impl FrameSelection {
    pub const FRAME_LIMIT: usize = 24;
    const MIN_INTERVAL: Duration = Duration::from_millis(10);

    pub fn select<'a>(&self, frames: &[(usize, &'a Frame)]) -> Vec<(usize, &'a Frame)> {
        if frames.is_empty() {
            return Vec::new();
        }

        let mut indexes: Vec<usize> = match self {
            Self::Count(count) => {
                let count = (*count).clamp(1, Self::FRAME_LIMIT).min(frames.len());

                if count == 1 {
                    vec![frames.len() - 1]
                } else {
                    (0..count)
                        .map(|step| step * (frames.len() - 1) / (count - 1))
                        .collect()
                }
            }
            Self::Interval(interval) => Self::select_by_interval(frames, *interval),
            Self::Times(times) => Self::select_by_times(frames, times),
        };

        indexes.dedup();

        let skip = indexes.len().saturating_sub(Self::FRAME_LIMIT);

        indexes[skip..].iter().map(|&index| frames[index]).collect()
    }

    pub fn describe_time_matches(&self, frames: &[(usize, &Frame)]) -> Vec<String> {
        let Self::Times(times) = self else {
            return Vec::new();
        };
        let Some(&(_, first)) = frames.first() else {
            return Vec::new();
        };
        let mut times = times.clone();
        let mut notes = Vec::new();
        let mut frame_groups: Vec<(usize, Vec<Duration>)> = Vec::new();

        times.sort_unstable();
        times.dedup();

        for time in times {
            let index = frames.partition_point(|(_, frame)| frame.time <= time);

            match index.checked_sub(1) {
                None if frames[0].0 > 1 => notes.push(format!(
                    "{:.2} s is in frames no longer kept: only the last {} frames are, the oldest (#{}) at {:.2} s.",
                    time.as_secs_f64(),
                    FrameLog::FRAME_LIMIT,
                    frames[0].0,
                    first.time.as_secs_f64()
                )),
                None => notes.push(format!(
                    "{:.2} s is before the first frame, at {:.2} s.",
                    time.as_secs_f64(),
                    first.time.as_secs_f64()
                )),
                Some(index) => match frame_groups.last_mut() {
                    Some((last, group)) if *last == index => group.push(time),
                    _ => frame_groups.push((index, vec![time])),
                },
            }
        }

        for (index, group) in frame_groups
            .into_iter()
            .filter(|(_, group)| group.len() > 1)
        {
            let labels: Vec<String> = group
                .iter()
                .map(|time| format!("{:.2} s", time.as_secs_f64()))
                .collect();

            notes.push(format!(
                "{} show the same frame #{}.",
                labels.join(", "),
                frames[index].0
            ));
        }

        notes
    }

    fn select_by_times(frames: &[(usize, &Frame)], times: &[Duration]) -> Vec<usize> {
        let mut times = times.to_vec();

        times.sort_unstable();

        times
            .into_iter()
            .filter_map(|time| {
                let index = frames.partition_point(|(_, frame)| frame.time <= time);

                (index > 0).then_some(index - 1)
            })
            .collect()
    }

    fn select_by_interval(frames: &[(usize, &Frame)], interval: Duration) -> Vec<usize> {
        let interval = interval.max(Self::MIN_INTERVAL);
        let end = frames[frames.len() - 1].1.time;
        let mut indexes = Vec::new();
        let mut tick = frames[0].1.time;
        let mut index = 0;

        while tick <= end {
            while frames
                .get(index + 1)
                .is_some_and(|(_, frame)| frame.time <= tick)
            {
                index += 1;
            }

            indexes.push(index);
            tick += interval;
        }

        indexes.push(frames.len() - 1);

        indexes
    }
}
