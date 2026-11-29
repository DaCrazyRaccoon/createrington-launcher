use serde::{Deserialize, Serialize};
use serde_json::Value;

const FORMAT_MARK: char = '§';
/// The lines of a message the launcher keeps: the game's server list shows two.
pub(crate) const LINES_KEPT: usize = 2;
/// The characters of one line the launcher keeps, far more than a row of the game or of the Servers page shows.
pub(crate) const LINE_CHARS_KEPT: usize = 256;

/// One run of a server's message of the day with the formatting the game would draw it in. The colour is `#rrggbb`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct StyledText {
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bold: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub italic: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub underlined: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub strikethrough: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub obfuscated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Style {
    color: Option<String>,
    bold: bool,
    italic: bool,
    underlined: bool,
    strikethrough: bool,
    obfuscated: bool,
}

impl Style {
    fn run(&self, text: String) -> StyledText {
        StyledText {
            text,
            color: self.color.clone(),
            bold: self.bold,
            italic: self.italic,
            underlined: self.underlined,
            strikethrough: self.strikethrough,
            obfuscated: self.obfuscated,
        }
    }

    fn is_of(&self, run: &StyledText) -> bool {
        self.color == run.color
            && self.bold == run.bold
            && self.italic == run.italic
            && self.underlined == run.underlined
            && self.strikethrough == run.strikethrough
            && self.obfuscated == run.obfuscated
    }

    fn over(&self, component: &serde_json::Map<String, Value>) -> Self {
        let flag = |name: &str, inherited: bool| {
            component
                .get(name)
                .and_then(Value::as_bool)
                .unwrap_or(inherited)
        };
        Self {
            color: match component.get("color").and_then(Value::as_str) {
                Some(named) => color_of(named).or_else(|| self.color.clone()),
                None => self.color.clone(),
            },
            bold: flag("bold", self.bold),
            italic: flag("italic", self.italic),
            underlined: flag("underlined", self.underlined),
            strikethrough: flag("strikethrough", self.strikethrough),
            obfuscated: flag("obfuscated", self.obfuscated),
        }
    }
}

/// What the launcher keeps of a message of the day as the status answer carries it: plain text, a chat component, or a list of them, with the formatting codes inside the text. The message is split into lines where its text breaks, and only the first `LINES_KEPT` lines are kept, each up to `LINE_CHARS_KEPT` characters, with neighbouring text of one style as one run. Empty lines at the end are dropped.
pub(crate) fn lines_of(description: &Value) -> Vec<Vec<StyledText>> {
    let mut message = Message::new();
    walk(description, &Style::default(), &mut message);
    message.into_lines()
}

struct Message {
    lines: Vec<Vec<StyledText>>,
    chars_in_line: usize,
    is_full: bool,
}

impl Message {
    fn new() -> Self {
        Self {
            lines: vec![Vec::new()],
            chars_in_line: 0,
            is_full: false,
        }
    }

    fn put(&mut self, style: &Style, c: char) {
        if self.is_full {
            return;
        }
        if c == '\n' {
            if self.lines.len() == LINES_KEPT {
                self.is_full = true;
            } else {
                self.lines.push(Vec::new());
                self.chars_in_line = 0;
            }
            return;
        }
        if self.chars_in_line == LINE_CHARS_KEPT {
            return;
        }
        let Some(line) = self.lines.last_mut() else {
            return;
        };
        self.chars_in_line += 1;
        match line.last_mut() {
            Some(run) if style.is_of(run) => run.text.push(c),
            _ => line.push(style.run(c.to_string())),
        }
    }

    fn into_lines(mut self) -> Vec<Vec<StyledText>> {
        while self.lines.last().is_some_and(Vec::is_empty) {
            self.lines.pop();
        }
        self.lines
    }
}

fn walk(value: &Value, inherited: &Style, message: &mut Message) {
    if message.is_full {
        return;
    }
    match value {
        Value::String(text) => legacy(text, inherited, message),
        Value::Array(items) => {
            let mut style = inherited.clone();
            for (index, item) in items.iter().enumerate() {
                if index == 0 {
                    if let Value::Object(component) = item {
                        style = inherited.over(component);
                    }
                    walk(item, inherited, message);
                } else {
                    walk(item, &style, message);
                }
            }
        }
        Value::Object(component) => {
            let style = inherited.over(component);
            if let Some(text) = component.get("text").and_then(Value::as_str) {
                legacy(text, &style, message);
            }
            if let Some(Value::Array(extra)) = component.get("extra") {
                for item in extra {
                    walk(item, &style, message);
                }
            }
        }
        _ => {}
    }
}

fn legacy(text: &str, base: &Style, message: &mut Message) {
    let mut style = base.clone();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if message.is_full {
            return;
        }
        if c != FORMAT_MARK {
            message.put(&style, c);
            continue;
        }
        let Some(code) = chars.next() else {
            break;
        };
        style = match code.to_ascii_lowercase() {
            'k' => Style {
                obfuscated: true,
                ..style
            },
            'l' => Style {
                bold: true,
                ..style
            },
            'm' => Style {
                strikethrough: true,
                ..style
            },
            'n' => Style {
                underlined: true,
                ..style
            },
            'o' => Style {
                italic: true,
                ..style
            },
            'r' => base.clone(),
            digit => match legacy_color(digit) {
                Some(color) => Style {
                    color: Some(color.to_owned()),
                    ..Style::default()
                },
                None => {
                    message.put(&style, c);
                    message.put(&style, code);
                    continue;
                }
            },
        };
    }
}

fn legacy_color(code: char) -> Option<&'static str> {
    Some(match code {
        '0' => "#000000",
        '1' => "#0000aa",
        '2' => "#00aa00",
        '3' => "#00aaaa",
        '4' => "#aa0000",
        '5' => "#aa00aa",
        '6' => "#ffaa00",
        '7' => "#aaaaaa",
        '8' => "#555555",
        '9' => "#5555ff",
        'a' => "#55ff55",
        'b' => "#55ffff",
        'c' => "#ff5555",
        'd' => "#ff55ff",
        'e' => "#ffff55",
        'f' => "#ffffff",
        _ => return None,
    })
}

fn color_of(named: &str) -> Option<String> {
    let code = match named {
        "black" => '0',
        "dark_blue" => '1',
        "dark_green" => '2',
        "dark_aqua" => '3',
        "dark_red" => '4',
        "dark_purple" => '5',
        "gold" => '6',
        "gray" => '7',
        "dark_gray" => '8',
        "blue" => '9',
        "green" => 'a',
        "aqua" => 'b',
        "red" => 'c',
        "light_purple" => 'd',
        "yellow" => 'e',
        "white" => 'f',
        hex => {
            let digits = hex.strip_prefix('#')?;
            if digits.len() != 6 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                return None;
            }
            return Some(hex.to_ascii_lowercase());
        }
    };
    legacy_color(code).map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn parse(description: &Value) -> Vec<StyledText> {
        lines_of(description).into_iter().flatten().collect()
    }

    fn texts(lines: &[Vec<StyledText>]) -> Vec<String> {
        lines
            .iter()
            .map(|line| line.iter().map(|run| run.text.as_str()).collect())
            .collect()
    }

    fn plain(text: &str) -> StyledText {
        StyledText {
            text: text.into(),
            ..StyledText::default()
        }
    }

    #[test]
    fn plain_text_and_formatting_codes_become_runs() {
        assert_eq!(parse(&json!("Welcome")), [plain("Welcome")]);
        assert_eq!(
            parse(&json!("§6§lRails§r 'n §bSails§x")),
            [
                StyledText {
                    text: "Rails".into(),
                    color: Some("#ffaa00".into()),
                    bold: true,
                    ..StyledText::default()
                },
                plain(" 'n "),
                StyledText {
                    text: "Sails§x".into(),
                    color: Some("#55ffff".into()),
                    ..StyledText::default()
                },
            ]
        );
        assert_eq!(parse(&json!("")), []);
        assert_eq!(parse(&json!("§")), []);
    }

    #[test]
    fn a_colour_code_drops_the_formatting_before_it() {
        let runs = parse(&json!("§l§kab§ccd"));
        assert_eq!(
            runs,
            [
                StyledText {
                    text: "ab".into(),
                    bold: true,
                    obfuscated: true,
                    ..StyledText::default()
                },
                StyledText {
                    text: "cd".into(),
                    color: Some("#ff5555".into()),
                    ..StyledText::default()
                },
            ]
        );
    }

    #[test]
    fn components_inherit_their_parents_style_and_siblings_the_first_ones() {
        let runs = parse(&json!({
            "text": "A ",
            "color": "gold",
            "bold": true,
            "extra": [
                {"text": "B", "italic": true, "bold": false},
                {"text": "§rC", "color": "#12ABef"},
                "D"
            ]
        }));
        assert_eq!(
            runs,
            [
                StyledText {
                    text: "A ".into(),
                    color: Some("#ffaa00".into()),
                    bold: true,
                    ..StyledText::default()
                },
                StyledText {
                    text: "B".into(),
                    color: Some("#ffaa00".into()),
                    italic: true,
                    ..StyledText::default()
                },
                StyledText {
                    text: "C".into(),
                    color: Some("#12abef".into()),
                    bold: true,
                    ..StyledText::default()
                },
                StyledText {
                    text: "D".into(),
                    color: Some("#ffaa00".into()),
                    bold: true,
                    ..StyledText::default()
                },
            ]
        );

        let list = parse(&json!([{"text": "one", "color": "red"}, {"text": "two"}, "three"]));
        assert_eq!(
            list,
            [StyledText {
                text: "onetwothree".into(),
                color: Some("#ff5555".into()),
                ..StyledText::default()
            }]
        );
    }

    #[test]
    fn neighbouring_text_of_one_style_is_one_run() {
        assert_eq!(
            parse(&json!("§aA§aB§a§lC§a§lD§rE§rF")),
            [
                StyledText {
                    text: "AB".into(),
                    color: Some("#55ff55".into()),
                    ..StyledText::default()
                },
                StyledText {
                    text: "CD".into(),
                    color: Some("#55ff55".into()),
                    bold: true,
                    ..StyledText::default()
                },
                plain("EF"),
            ]
        );
        let split = lines_of(&json!("§aA\n§aB"));
        assert_eq!(texts(&split), ["A", "B"]);
    }

    #[test]
    fn only_the_first_lines_and_the_start_of_each_are_kept() {
        let long = format!("{}\n§c{}\nthird", "a".repeat(1000), "é".repeat(1000));
        let kept = lines_of(&json!(long));
        assert_eq!(
            texts(&kept),
            ["a".repeat(LINE_CHARS_KEPT), "é".repeat(LINE_CHARS_KEPT)]
        );
        assert_eq!(kept[1][0].color.as_deref(), Some("#ff5555"));

        let rainbow = "§aA§cB".repeat(1000);
        let kept = lines_of(
            &json!({"text": "", "extra": [rainbow, "\n", "two", "\n", {"text": "three"}]}),
        );
        assert_eq!(kept.len(), LINES_KEPT);
        assert_eq!(kept[0].len(), LINE_CHARS_KEPT);
        assert_eq!(texts(&kept)[1], "two");

        assert_eq!(texts(&lines_of(&json!("\n\nthird"))), Vec::<String>::new());
        assert_eq!(texts(&lines_of(&json!("\nsecond\nthird"))), ["", "second"]);
    }

    #[test]
    fn what_is_no_text_is_skipped_and_unknown_colours_are_inherited() {
        assert_eq!(parse(&json!({"translate": "x"})), []);
        assert_eq!(parse(&json!(42)), []);
        let runs = parse(
            &json!({"text": "a", "color": "gold", "extra": [{"text": "b", "color": "nope"}]}),
        );
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].text, "ab");
        assert_eq!(runs[0].color.as_deref(), Some("#ffaa00"));
        assert_eq!(color_of("#12345"), None);
        assert_eq!(color_of("#12345g"), None);
    }

    #[test]
    fn a_message_breaks_into_lines_where_its_text_does() {
        let split = lines_of(
            &json!({"text": "", "extra": [{"color": "gold", "text": "One"}, "\n", {"color": "white", "text": "Two"}, "\n\n"]}),
        );
        assert_eq!(split.len(), 2);
        assert_eq!(split[0].len(), 1);
        assert_eq!(split[0][0].text, "One");
        assert_eq!(split[1][0].text, "Two");
        assert_eq!(split[1][0].color.as_deref(), Some("#ffffff"));

        let mixed = lines_of(&json!("§aA§c\nB"));
        assert_eq!(texts(&mixed), ["A", "B"]);
        assert_eq!(mixed[0][0].color.as_deref(), Some("#55ff55"));
        assert_eq!(mixed[1][0].color.as_deref(), Some("#ff5555"));
        assert_eq!(lines_of(&json!("")), Vec::<Vec<StyledText>>::new());
    }

    #[test]
    fn runs_round_trip_through_json_without_the_flags_that_are_off() {
        let run = StyledText {
            text: "x".into(),
            color: Some("#ffaa00".into()),
            bold: true,
            ..StyledText::default()
        };
        let text = serde_json::to_string(&run).unwrap();
        assert_eq!(text, r##"{"text":"x","color":"#ffaa00","bold":true}"##);
        assert_eq!(serde_json::from_str::<StyledText>(&text).unwrap(), run);
    }
}
