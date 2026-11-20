use greyhack_terminal_text::{LineSplitRule, TerminalReport};

/// `lines` as printed, in a 1000 pixels wide window `height` pixels high.
pub fn report_of(lines: &[&str], height: f32) -> TerminalReport {
    let lines: Vec<String> = lines.iter().map(|&line| line.to_owned()).collect();

    TerminalReport::new(&lines, LineSplitRule::Game, 1000.0, height)
}
