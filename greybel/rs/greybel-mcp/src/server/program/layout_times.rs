use std::time::Duration;

use greybel_runtime::protocol::GameLayout;

#[derive(Default)]
pub struct LayoutTimeList {
    layouts: Vec<GameLayout>,
}

impl LayoutTimeList {
    pub const fn new() -> Self {
        Self {
            layouts: Vec::new(),
        }
    }

    pub fn add(&mut self, layout: GameLayout) {
        self.layouts.push(layout);
    }

    pub fn format(&self) -> Option<String> {
        let mut sections = Vec::new();

        if let Some(text) = self.format_text() {
            sections.push(text);
        }

        if let Some(extension) = self.format_extension() {
            sections.push(extension);
        }

        (!sections.is_empty()).then(|| sections.join("\n"))
    }

    pub fn format_presents(&self, update_count: usize) -> Option<String> {
        let mut counts: Vec<u32> = self
            .layouts
            .iter()
            .filter(|layout| layout.extension_microseconds.is_some())
            .filter_map(|layout| layout.present_count)
            .collect();

        if counts.is_empty() {
            return None;
        }

        let total: u64 = counts.iter().map(|&count| u64::from(count)).sum();

        counts.resize(update_count.max(counts.len()), 0);
        counts.sort_unstable();

        Some(format!(
            "Terminal updates carried {total} canvas frames (`present` commands): median {} per update, max {}.",
            counts[(counts.len() - 1) / 2],
            counts[counts.len() - 1]
        ))
    }

    fn format_text(&self) -> Option<String> {
        let layouts: Vec<&GameLayout> = self
            .layouts
            .iter()
            .filter(|layout| layout.extension_microseconds.is_none())
            .collect();
        let longest = layouts
            .iter()
            .max_by_key(|layout| layout.layout_microseconds)?;
        let mut times: Vec<u64> = layouts
            .iter()
            .map(|layout| layout.layout_microseconds)
            .collect();

        times.sort_unstable();

        let percentile = |share: usize| times[(times.len() - 1) * share / 100];

        Some(format!(
            "Grey Hack's terminal drew {} output batches: median {}, 90th percentile {}, longest {} ({} characters at \
             {:.2} s). It draws on the game's main thread beside the running program, and output that arrives while it \
             draws waits for the next drawing.",
            times.len(),
            Self::format_time(percentile(50)),
            Self::format_time(percentile(90)),
            Self::format_time(longest.layout_microseconds),
            longest.character_count,
            Duration::from_micros(longest.time_microseconds).as_secs_f64()
        ))
    }

    fn format_extension(&self) -> Option<String> {
        let updates: Vec<&GameLayout> = self
            .layouts
            .iter()
            .filter(|layout| {
                layout.extension_microseconds.is_some()
                    && layout
                        .command_character_count
                        .is_some_and(|count| count > 0)
            })
            .collect();

        if updates.is_empty() {
            return None;
        }

        let mut times: Vec<u64> = updates
            .iter()
            .filter_map(|layout| layout.extension_microseconds)
            .collect();
        let mut characters: Vec<u32> = updates
            .iter()
            .filter_map(|layout| layout.command_character_count)
            .collect();

        times.sort_unstable();
        characters.sort_unstable();

        Some(format!(
            "Grey Hack drew the terminal-extension commands of {} updates: median {}, 90th percentile {}, max {}; \
             median {} command characters per update.",
            times.len(),
            Self::format_time(times[(times.len() - 1) / 2]),
            Self::format_time(times[(times.len() - 1) * 90 / 100]),
            Self::format_time(times[times.len() - 1]),
            characters[(characters.len() - 1) / 2]
        ))
    }

    fn format_time(microseconds: u64) -> String {
        format!(
            "{:.1} ms",
            Duration::from_micros(microseconds).as_secs_f64() * 1000.0
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_report_text_and_extension_times_separately() {
        let mut layouts = LayoutTimeList::new();

        layouts.add(layout(1_000, 10, None, None, Some(0)));
        layouts.add(layout(3_000, 20, None, None, Some(0)));
        layouts.add(layout(0, 0, Some(2_000), Some(30), Some(2)));
        layouts.add(layout(0, 0, Some(8_000), Some(50), Some(3)));

        assert_eq!(
            layouts.format().as_deref(),
            Some(
                "Grey Hack's terminal drew 2 output batches: median 1.0 ms, 90th percentile 1.0 ms, longest 3.0 ms \
                 (20 characters at 0.00 s). It draws on the game's main thread beside the running program, and output \
                 that arrives while it draws waits for the next drawing.\nGrey Hack drew the terminal-extension \
                 commands of 2 updates: median 2.0 ms, 90th percentile 2.0 ms, max 8.0 ms; median 30 command \
                 characters per update."
            )
        );
    }

    #[test]
    fn should_count_canvas_frames_across_terminal_updates() {
        let mut layouts = LayoutTimeList::new();

        layouts.add(layout(1_000, 10, None, None, Some(0)));
        layouts.add(layout(0, 0, Some(2_000), Some(30), Some(2)));
        layouts.add(layout(0, 0, Some(8_000), Some(50), Some(3)));

        assert_eq!(
            layouts.format_presents(4).as_deref(),
            Some(
                "Terminal updates carried 5 canvas frames (`present` commands): median 0 per update, max 3."
            )
        );
    }

    #[test]
    fn should_count_mixed_text_and_command_updates_once() {
        let mut layouts = LayoutTimeList::new();

        layouts.add(layout(1_000, 10, None, None, Some(0)));
        layouts.add(layout(500, 5, None, None, Some(0)));
        layouts.add(layout(0, 0, Some(2_000), Some(30), Some(2)));

        assert_eq!(
            layouts.format_presents(1).as_deref(),
            Some(
                "Terminal updates carried 2 canvas frames (`present` commands): median 2 per update, max 2."
            )
        );
    }

    #[test]
    fn should_omit_canvas_frames_for_an_older_hook() {
        let mut layouts = LayoutTimeList::new();

        layouts.add(layout(1_000, 10, None, None, None));

        assert_eq!(layouts.format_presents(1), None);
    }

    fn layout(
        layout_microseconds: u64,
        character_count: u32,
        extension_microseconds: Option<u64>,
        command_character_count: Option<u32>,
        present_count: Option<u32>,
    ) -> GameLayout {
        GameLayout {
            time_microseconds: 0,
            layout_microseconds,
            character_count,
            extension_microseconds,
            command_character_count,
            present_count,
        }
    }
}
