use std::fmt::Write as _;
use std::time::Duration;

/// The terminal after one output batch, which is one update of what the player sees.
#[derive(Debug, Clone)]
pub struct Frame {
    /// Time since the program started.
    pub time: Duration,
    pub rich_lines: Vec<String>,
    /// UTF-16 units printed in the batch, tags included, as Grey Hack counts them.
    pub units: usize,
}

/// The recorded frames of a run, numbered from 1; the oldest are drop_count past `FRAME_LIMIT`.
#[derive(Debug, Default)]
pub struct FrameLog {
    frames: Vec<Frame>,
    drop_count: usize,
}

/// Which frames a contact sheet shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FrameSelection {
    /// This many frames spread evenly over the log, the first and the last included.
    Count(usize),
    /// The latest frame at each multiple of the interval.
    Interval(Duration),
}

impl FrameLog {
    const BATCH_LIMIT: usize = 160_000;
    pub const FRAME_LIMIT: usize = 2000;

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

    /// The number of the next frame recorded.
    pub const fn next_number(&self) -> usize {
        self.drop_count + self.frames.len() + 1
    }

    /// The frames numbered `first` and later, with their numbers.
    pub fn list_from(&self, first: usize) -> Vec<(usize, &Frame)> {
        self.frames
            .iter()
            .enumerate()
            .map(|(index, frame)| (self.drop_count + index + 1, frame))
            .filter(|(number, _)| *number >= first)
            .collect()
    }

    pub fn format_statistics(&self) -> String {
        let Some(last) = self.frames.last() else {
            return "Frames: none; the program sent no output.".to_owned();
        };
        let mut text = format!(
            "Frames: {} in {:.2} s",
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
                "; interval median {:.3} s, max {:.3} s before frame {number} at {:.2} s",
                durations[durations.len() / 2].as_secs_f64(),
                longest.as_secs_f64(),
                self.frames[number - self.drop_count - 1].time.as_secs_f64()
            );
        }

        let mut units: Vec<usize> = self.frames.iter().map(|frame| frame.units).collect();

        units.sort_unstable();

        let _ = write!(
            text,
            ".\nOutput per frame: median {} characters, max {}; Grey Hack keeps {} per batch.",
            units[units.len() / 2],
            units[units.len() - 1],
            Self::BATCH_LIMIT
        );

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

    /// Selects at most `FRAME_LIMIT` of `frames`, which are in recording order.
    pub fn select<'a>(&self, frames: &[(usize, &'a Frame)]) -> Vec<(usize, &'a Frame)> {
        if frames.is_empty() {
            return Vec::new();
        }

        let mut indexes: Vec<usize> = match *self {
            Self::Count(count) => {
                let count = count.clamp(1, Self::FRAME_LIMIT).min(frames.len());

                if count == 1 {
                    vec![frames.len() - 1]
                } else {
                    (0..count)
                        .map(|step| step * (frames.len() - 1) / (count - 1))
                        .collect()
                }
            }
            Self::Interval(interval) => Self::select_by_interval(frames, interval),
        };

        indexes.dedup();

        let skip = indexes.len().saturating_sub(Self::FRAME_LIMIT);

        indexes[skip..].iter().map(|&index| frames[index]).collect()
    }

    /// The latest frame at each tick from the first frame's time, and the last frame.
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
