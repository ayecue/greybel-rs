pub struct TerminalLayout {
    pub name: &'static str,
    pub source: &'static str,
    /// Measurements known to differ between Grey Hack and the simulator, such as `row 10 height`.
    pub known_differences: &'static [&'static str],
}

pub const TERMINAL_LAYOUTS: &[TerminalLayout] = &[
    TerminalLayout {
        name: "a-separate-lines",
        source: "for i in range(1, 12)\nprint(\"<size=8><line-height=8px>row \" + i)\nend for",
        known_differences: &[],
    },
    TerminalLayout {
        name: "b-br-line-height",
        source: "rows = []\nfor i in range(1, 12)\nrows.push(\"row \" + i)\nend for\nprint(\"<size=8><line-height=8px>\" + rows.join(\"<br>\"))",
        known_differences: &[],
    },
    TerminalLayout {
        name: "scaled-line-height",
        source: "rows = []\nfor i in range(1, 4)\nrows.push(\"row \" + i)\nend for\nprint(\"<size=9.5><scale=1.40><line-height=12px>\" + rows.join(\"<br>\"))",
        known_differences: &[],
    },
    TerminalLayout {
        name: "c-br-default",
        source: "rows = []\nfor i in range(1, 12)\nrows.push(\"row \" + i)\nend for\nprint(rows.join(\"<br>\"))",
        known_differences: &[],
    },
    TerminalLayout {
        name: "size",
        source: "print(\"<size=8>small</size> <size=13>large</size>\")",
        known_differences: &[],
    },
    TerminalLayout {
        name: "cspace",
        source: "print(\"<cspace=2>wide</cspace>\")\nprint(\"<cspace=-0.5>tight</cspace>\")",
        known_differences: &[],
    },
    TerminalLayout {
        name: "d-voffset",
        source: "print(\"<size=13>AAAA<pos=0><voffset=-0.5em>BBBB\")",
        known_differences: &[],
    },
    TerminalLayout {
        name: "pos-indent",
        source: "print(\"<indent=200px>AAAA<pos=0px>B<br>CCCC\")",
        known_differences: &[],
    },
    TerminalLayout {
        name: "line-height-zero",
        source: "print(\"<line-height=0>first<br><pos=300px>second\")\nprint(\"next\")",
        known_differences: &[],
    },
    TerminalLayout {
        name: "voffset-rows",
        source: "print(\"<size=8><line-height=8px>row 1<br><voffset=-8px>row 2</voffset><br>row 3\")",
        known_differences: &[],
    },
    TerminalLayout {
        name: "mark",
        source: "print(\"before <mark=#00ff0080>marked</mark> after\")",
        known_differences: &[],
    },
    TerminalLayout {
        name: "color-alpha",
        source: "print(\"<color=#ff0000>red</color> <color=#00ff0080>alpha</color>\")",
        known_differences: &[],
    },
    TerminalLayout {
        name: "sprite",
        source: "print(\"before <sprite index=0> after\")",
        known_differences: &[],
    },
    TerminalLayout {
        name: "fullwidth-cjk",
        source: "print(\"ＡＢＣ　１２３ x\")",
        known_differences: &[],
    },
    TerminalLayout {
        name: "wrapping",
        source: "print(\"Wrapping uses a long sequence of words to cross the terminal content width and continue on another row without an explicit newline or break tag in the source text.\")",
        known_differences: &[],
    },
    TerminalLayout {
        name: "long-line-cut",
        source: "line = \"\"\nfor i in range(0, 279)\nline = line + \"x\"\nend for\nprint(line)",
        known_differences: &[],
    },
    TerminalLayout {
        name: "replace",
        source: "print(\"old\")\nprint(\"<color=#00ff00>new</color>\", true)",
        known_differences: &[],
    },
    TerminalLayout {
        name: "clear",
        source: "print(\"old\")\nclear_screen\nprint(\"new\")",
        known_differences: &[],
    },
];
