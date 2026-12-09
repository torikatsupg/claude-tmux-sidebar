//! What a Claude session's two lines show and in which order, chosen by the `@cts_line*` tmux options.

use std::collections::BTreeSet;

const LINE1_LEFT: &str = "@cts_line1_left";
const LINE1_RIGHT: &str = "@cts_line1_right";
const LINE2_LEFT: &str = "@cts_line2_left";
const LINE2_RIGHT: &str = "@cts_line2_right";
/// The one word that leaves a place empty; tmux cannot tell an empty option from an unset one.
const NONE: &str = "none";
/// A word with this prefix is a command part: the option holds a command, not a tmux format.
pub const COMMAND_PREFIX: &str = "@cts_cmd_";
/// `@cts_cmd_<name>_interval` holds the interval of `@cts_cmd_<name>`, so no command has such a name.
pub const INTERVAL_SUFFIX: &str = "_interval";
/// `@cts_cmd_shell` holds the shell the commands run in, so no command has that name.
const SHELL: &str = "shell";

/// A part the sidebar draws itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Builtin {
    Icon,
    Name,
    Branch,
    Tool,
    Age,
    Corner,
    Detail,
    /// The pane title alone, without its state mark.
    Title,
    Context,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    Builtin(Builtin),
    /// A tmux option, `@` included, whose value is a tmux format expanded for each pane.
    Custom(String),
    /// A `@cts_cmd_<name>` option, `@` included, whose value is a command run for each session.
    Command(String),
}

const DEFAULT_LINE1_LEFT: [Part; 3] = [
    Part::Builtin(Builtin::Icon),
    Part::Builtin(Builtin::Name),
    Part::Builtin(Builtin::Branch),
];
const DEFAULT_LINE1_RIGHT: [Part; 2] = [Part::Builtin(Builtin::Tool), Part::Builtin(Builtin::Age)];
const DEFAULT_LINE2_LEFT: [Part; 2] = [
    Part::Builtin(Builtin::Corner),
    Part::Builtin(Builtin::Detail),
];
const DEFAULT_LINE2_RIGHT: [Part; 1] = [Part::Builtin(Builtin::Context)];

/// The parts of each place, left to right.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parts {
    pub line1_left: Vec<Part>,
    pub line1_right: Vec<Part>,
    pub line2_left: Vec<Part>,
    pub line2_right: Vec<Part>,
    /// The `@` options in use, each once, in the order they first appear.
    names: Vec<String>,
    /// The `@cts_cmd_` options in use, each once, in the order they first appear.
    commands: Vec<String>,
}

impl Default for Parts {
    fn default() -> Self {
        Self {
            line1_left: DEFAULT_LINE1_LEFT.to_vec(),
            line1_right: DEFAULT_LINE1_RIGHT.to_vec(),
            line2_left: DEFAULT_LINE2_LEFT.to_vec(),
            line2_right: DEFAULT_LINE2_RIGHT.to_vec(),
            names: Vec::new(),
            commands: Vec::new(),
        }
    }
}

impl Parts {
    /// The places the options looked up with `option` ask for. A place whose option is unset or not
    /// valid keeps its default.
    pub fn from_options(option: impl Fn(&str) -> Option<String>) -> Self {
        let place = |name: &str, default: &[Part]| {
            option(name)
                .as_deref()
                .and_then(parse)
                .unwrap_or_else(|| default.to_vec())
        };
        let parts = Self {
            line1_left: place(LINE1_LEFT, &DEFAULT_LINE1_LEFT),
            line1_right: place(LINE1_RIGHT, &DEFAULT_LINE1_RIGHT),
            line2_left: place(LINE2_LEFT, &DEFAULT_LINE2_LEFT),
            line2_right: place(LINE2_RIGHT, &DEFAULT_LINE2_RIGHT),
            ..Self::default()
        };
        Self {
            names: parts.in_use(|part| match part {
                Part::Custom(name) => Some(name),
                _ => None,
            }),
            commands: parts.in_use(|part| match part {
                Part::Command(name) => Some(name),
                _ => None,
            }),
            ..parts
        }
    }

    /// A session has a second line unless both of its places are `none`, even when its parts are empty.
    pub fn second_line(&self) -> bool {
        !(self.line2_left.is_empty() && self.line2_right.is_empty())
    }

    /// The `@` options in use, each once, in the order they first appear.
    pub fn custom_names(&self) -> &[String] {
        &self.names
    }

    /// Where the option `name` is among [`Parts::custom_names`].
    pub fn position(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|n| n == name)
    }

    pub fn command_names(&self) -> &[String] {
        &self.commands
    }

    /// The names `name_of` picks from the places, each once, in the order they first appear.
    fn in_use(&self, name_of: fn(&Part) -> Option<&String>) -> Vec<String> {
        let places = [
            &self.line1_left,
            &self.line1_right,
            &self.line2_left,
            &self.line2_right,
        ];
        let mut seen = BTreeSet::new();
        places
            .into_iter()
            .flatten()
            .filter_map(name_of)
            .filter(|name| seen.insert(name.as_str()))
            .cloned()
            .collect()
    }
}

/// The parts of a place, `none` for none; `None` when empty or when any word is not a part.
fn parse(value: &str) -> Option<Vec<Part>> {
    let words: Vec<&str> = value.split_whitespace().collect();
    match words.as_slice() {
        [] => None,
        [NONE] => Some(Vec::new()),
        words => words.iter().map(|word| part(word)).collect(),
    }
}

fn part(word: &str) -> Option<Part> {
    let builtin = match word {
        "icon" => Builtin::Icon,
        "name" => Builtin::Name,
        "branch" => Builtin::Branch,
        "tool" => Builtin::Tool,
        "age" => Builtin::Age,
        "corner" => Builtin::Corner,
        "detail" => Builtin::Detail,
        "title" => Builtin::Title,
        "context" => Builtin::Context,
        // Before `custom`: as a format, the option would show the command's text itself.
        _ if word.starts_with(COMMAND_PREFIX) => return command(word),
        _ => return custom(word),
    };
    Some(Part::Builtin(builtin))
}

/// `@` and letters, digits, `_` or `-` only, so the name cannot carry anything into a tmux format.
fn custom(word: &str) -> Option<Part> {
    plain(word.strip_prefix('@')?).then(|| Part::Custom(word.to_owned()))
}

/// `@cts_cmd_<name>` with a plain `<name>` that is not an interval's or the shell's option.
fn command(word: &str) -> Option<Part> {
    let name = word.strip_prefix(COMMAND_PREFIX)?;
    let valid = plain(name) && !name.ends_with(INTERVAL_SUFFIX) && name != SHELL;
    valid.then(|| Part::Command(word.to_owned()))
}

fn plain(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}
