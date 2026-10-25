use serde::{Deserialize, Serialize};
use serde_json::Value;

const FORMAT_MARK: char = '§';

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

/// The message of the day as the status answer carries it: plain text, a chat component, or a list of them. Formatting codes inside the text count too. Runs without text are dropped.
pub(crate) fn parse(description: &Value) -> Vec<StyledText> {
    let mut runs = Vec::new();
    walk(description, &Style::default(), &mut runs);
    runs
}

/// The message as lines, split where the text breaks. Empty lines at the end are dropped.
pub(crate) fn lines(runs: Vec<StyledText>) -> Vec<Vec<StyledText>> {
    let mut lines: Vec<Vec<StyledText>> = vec![Vec::new()];
    for run in runs {
        let mut parts = run.text.split('\n').peekable();
        while let Some(part) = parts.next() {
            if !part.is_empty() {
                let mut piece = run.clone();
                piece.text = part.to_owned();
                if let Some(line) = lines.last_mut() {
                    line.push(piece);
                }
            }
            if parts.peek().is_some() {
                lines.push(Vec::new());
            }
        }
    }
    while lines.last().is_some_and(Vec::is_empty) {
        lines.pop();
    }
    lines
}

fn walk(value: &Value, inherited: &Style, runs: &mut Vec<StyledText>) {
    match value {
        Value::String(text) => legacy(text, inherited, runs),
        Value::Array(items) => {
            let mut style = inherited.clone();
            for (index, item) in items.iter().enumerate() {
                if index == 0 {
                    if let Value::Object(component) = item {
                        style = inherited.over(component);
                    }
                    walk(item, inherited, runs);
                } else {
                    walk(item, &style, runs);
                }
            }
        }
        Value::Object(component) => {
            let style = inherited.over(component);
            if let Some(text) = component.get("text").and_then(Value::as_str) {
                legacy(text, &style, runs);
            }
            if let Some(Value::Array(extra)) = component.get("extra") {
                for item in extra {
                    walk(item, &style, runs);
                }
            }
        }
        _ => {}
    }
}

fn legacy(text: &str, base: &Style, runs: &mut Vec<StyledText>) {
    let mut style = base.clone();
    let mut run = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != FORMAT_MARK {
            run.push(c);
            continue;
        }
        let Some(code) = chars.next() else {
            break;
        };
        let next = match code.to_ascii_lowercase() {
            'k' => Style {
                obfuscated: true,
                ..style.clone()
            },
            'l' => Style {
                bold: true,
                ..style.clone()
            },
            'm' => Style {
                strikethrough: true,
                ..style.clone()
            },
            'n' => Style {
                underlined: true,
                ..style.clone()
            },
            'o' => Style {
                italic: true,
                ..style.clone()
            },
            'r' => base.clone(),
            digit => match legacy_color(digit) {
                Some(color) => Style {
                    color: Some(color.to_owned()),
                    ..Style::default()
                },
                None => {
                    run.push(c);
                    run.push(code);
                    continue;
                }
            },
        };
        push(runs, &style, &mut run);
        style = next;
    }
    push(runs, &style, &mut run);
}

fn push(runs: &mut Vec<StyledText>, style: &Style, run: &mut String) {
    if run.is_empty() {
        return;
    }
    runs.push(style.run(std::mem::take(run)));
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
        assert!(list
            .iter()
            .all(|run| run.color.as_deref() == Some("#ff5555")));
        assert_eq!(list.len(), 3);
    }

    #[test]
    fn what_is_no_text_is_skipped_and_unknown_colours_are_inherited() {
        assert_eq!(parse(&json!({"translate": "x"})), []);
        assert_eq!(parse(&json!(42)), []);
        let runs = parse(
            &json!({"text": "a", "color": "gold", "extra": [{"text": "b", "color": "nope"}]}),
        );
        assert_eq!(runs[1].color.as_deref(), Some("#ffaa00"));
        assert_eq!(color_of("#12345"), None);
        assert_eq!(color_of("#12345g"), None);
    }

    #[test]
    fn a_message_breaks_into_lines_where_its_text_does() {
        let runs = parse(
            &json!({"text": "", "extra": [{"color": "gold", "text": "One"}, "\n", {"color": "white", "text": "Two"}, "\n\n"]}),
        );
        let split = lines(runs);
        assert_eq!(split.len(), 2);
        assert_eq!(split[0].len(), 1);
        assert_eq!(split[0][0].text, "One");
        assert_eq!(split[1][0].text, "Two");
        assert_eq!(split[1][0].color.as_deref(), Some("#ffffff"));

        let mixed = lines(parse(&json!("§aA\nB§c\nC")));
        assert_eq!(
            mixed
                .iter()
                .map(|line| line.iter().map(|run| run.text.as_str()).collect::<String>())
                .collect::<Vec<_>>(),
            ["A", "B", "C"]
        );
        assert_eq!(mixed[2][0].color.as_deref(), Some("#ff5555"));
        assert_eq!(lines(Vec::new()), Vec::<Vec<StyledText>>::new());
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
