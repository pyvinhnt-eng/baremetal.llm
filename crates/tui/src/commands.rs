//! Structured terminal command parser for the Phase 14 TUI.
//!
//! OWNER: Agent A. The parser is pure and side-effect free: it turns a typed
//! command line into a [`Command`] with typed arguments, or a clear
//! [`CommandError`]. Dispatch to `App`/`Engine` interfaces happens in wave 2.
//!
//! There is deliberately no shell, process spawn, dynamic compilation or code
//! execution here, and commands cannot bypass thermal or memory limits: range
//! checks in this module are only the first, syntax-level gate; wave 2 still
//! validates settings against the model and platform defensively.
//!
//! Grammar: optional surrounding whitespace, `/` + ASCII command name
//! (case-insensitive), then whitespace-separated arguments. Input is bounded
//! to [`MAX_COMMAND_LEN`] bytes before any allocation-heavy work; Unicode
//! arguments are handled as valid UTF-8 and rejected with a clear error when
//! the command requires ASCII (numbers, theme names).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

/// Maximum accepted input length in bytes.
pub const MAX_COMMAND_LEN: usize = 256;
/// Maximum length of a model or backend name argument in Unicode scalar
/// values.
pub const MAX_NAME_CHARS: usize = 128;
/// Inclusive context-length range accepted by `/ctx`.
pub const MIN_CONTEXT_TOKENS: u32 = 32;
pub const MAX_CONTEXT_TOKENS: u32 = 65_536;
/// Inclusive worker-count range accepted by `/threads`. The platform still
/// clamps to its actual CPU count in wave 2.
pub const MIN_THREADS: u32 = 1;
pub const MAX_THREADS: u32 = 256;
/// Inclusive temperature range accepted by `/temp`.
pub const MIN_TEMPERATURE: f32 = 0.0;
pub const MAX_TEMPERATURE: f32 = 2.0;

/// Static help text for `/help`.
pub const HELP_TEXT: &str = "\
Commands:
  /help                                  show this command list
  /stats                                 show live generation and engine stats
  /bench                                 open the Benchmark workspace
  /clear                                 clear the conversation view (confirm first)
  /new                                   start a new conversation (resets KV cache)
  /model [name]                          show or select the active model
  /ctx <tokens>                          set context length (32..65536)
  /threads <n>                           set worker threads (1..256, capped by platform)
  /backend [name]                        show or select the inference backend
  /theme <name>                          phosphor-green, amber-terminal, monochrome, cyberpunk
  /temp <value>                          set sampling temperature (0.0..2.0)
  /memory                                open the memory breakdown
  /diag                                  open diagnostics and the event log";

/// The four supported presentation themes (theme names are also used by
/// `/theme`; themes never alter inference state).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeId {
    /// Default near-black / muted phosphor green.
    PhosphorGreen,
    /// Near-black / amber terminal.
    AmberTerminal,
    /// Near-black / soft grayscale.
    Monochrome,
    /// Near-black / cyan-magenta cyberpunk accent.
    Cyberpunk,
}

impl ThemeId {
    pub const ALL: [Self; 4] = [
        Self::PhosphorGreen,
        Self::AmberTerminal,
        Self::Monochrome,
        Self::Cyberpunk,
    ];

    /// Canonical name displayed to the user.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PhosphorGreen => "phosphor-green",
            Self::AmberTerminal => "amber-terminal",
            Self::Monochrome => "monochrome",
            Self::Cyberpunk => "cyberpunk",
        }
    }

    /// Parses a canonical name or documented alias, ASCII case-insensitively.
    pub fn parse(input: &str) -> Option<Self> {
        let matches = |name: &str| input.eq_ignore_ascii_case(name);
        if matches("phosphor-green")
            || matches("phosphor")
            || matches("green")
            || matches("default")
        {
            Some(Self::PhosphorGreen)
        } else if matches("amber-terminal") || matches("amber") || matches("terminal-amber") {
            Some(Self::AmberTerminal)
        } else if matches("monochrome") || matches("mono") {
            Some(Self::Monochrome)
        } else if matches("cyberpunk") || matches("cyber") {
            Some(Self::Cyberpunk)
        } else {
            None
        }
    }
}

/// Typed command produced by [`parse`].
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Help,
    Stats,
    Bench,
    /// Clear the visible conversation (wave 2 applies confirmation policy).
    Clear,
    /// Start a new conversation and reset the engine KV cache.
    New,
    /// `None` reports the current model; `Some(name)` selects a model.
    Model(Option<String>),
    /// Context length in tokens (`MIN_CONTEXT_TOKENS..=MAX_CONTEXT_TOKENS`).
    Ctx(u32),
    /// Worker thread count (`MIN_THREADS..=MAX_THREADS`).
    Threads(u32),
    /// `None` reports the current backend; `Some(name)` selects a backend.
    Backend(Option<String>),
    Theme(ThemeId),
    /// Sampling temperature in `MIN_TEMPERATURE..=MAX_TEMPERATURE`.
    Temp(f32),
    Memory,
    Diag,
}

impl Command {
    /// Canonical command name without the leading slash.
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Help => "help",
            Self::Stats => "stats",
            Self::Bench => "bench",
            Self::Clear => "clear",
            Self::New => "new",
            Self::Model(_) => "model",
            Self::Ctx(_) => "ctx",
            Self::Threads(_) => "threads",
            Self::Backend(_) => "backend",
            Self::Theme(_) => "theme",
            Self::Temp(_) => "temp",
            Self::Memory => "memory",
            Self::Diag => "diag",
        }
    }
}

/// Clear, typed parse failure. Messages are printable without allocation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandError {
    /// Input was empty or whitespace only.
    Empty,
    /// Input did not start with `/`.
    NotACommand,
    /// Input exceeded [`MAX_COMMAND_LEN`] bytes.
    TooLong { max_bytes: usize },
    /// Slash command not in the supported list.
    UnknownCommand { name: String },
    /// Command does not accept arguments.
    UnexpectedArgument {
        command: &'static str,
        argument: String,
        usage: &'static str,
    },
    /// Command requires an argument.
    MissingArgument {
        command: &'static str,
        usage: &'static str,
    },
    /// Argument has the wrong shape (non-numeric, non-ASCII, too long, ...).
    InvalidArgument {
        command: &'static str,
        argument: String,
        expected: &'static str,
    },
    /// Numeric argument parsed but lies outside its allowed range.
    OutOfRange {
        command: &'static str,
        argument: String,
        min: &'static str,
        max: &'static str,
    },
    /// `/theme` argument is not a known theme.
    UnknownTheme { name: String },
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "empty command; type /help for the command list"),
            Self::NotACommand => write!(
                f,
                "not a /command; send a plain message without a leading '/' to chat"
            ),
            Self::TooLong { max_bytes } => {
                write!(f, "command too long (maximum {max_bytes} bytes)")
            }
            Self::UnknownCommand { name } => write!(
                f,
                "unknown command '{name}'; type /help for the command list"
            ),
            Self::UnexpectedArgument {
                command,
                argument,
                usage,
            } => write!(
                f,
                "unexpected argument '{argument}' for /{command}; usage: {usage}"
            ),
            Self::MissingArgument { command, usage } => {
                write!(f, "/{command} requires an argument; usage: {usage}")
            }
            Self::InvalidArgument {
                command,
                argument,
                expected,
            } => write!(
                f,
                "invalid argument '{argument}' for /{command}; expected {expected}"
            ),
            Self::OutOfRange {
                command,
                argument,
                min,
                max,
            } => write!(
                f,
                "argument '{argument}' for /{command} is out of range ({min}..={max})"
            ),
            Self::UnknownTheme { name } => write!(
                f,
                "unknown theme '{name}'; expected phosphor-green, amber-terminal, monochrome or cyberpunk"
            ),
        }
    }
}

fn usage_for(command: &str) -> &'static str {
    match command {
        "help" => "/help",
        "stats" => "/stats",
        "bench" => "/bench",
        "clear" => "/clear",
        "new" => "/new",
        "model" => "/model [name]",
        "ctx" => "/ctx <tokens> (32..65536)",
        "threads" => "/threads <n> (1..256)",
        "backend" => "/backend [name]",
        "theme" => "/theme <phosphor-green|amber-terminal|monochrome|cyberpunk>",
        "temp" => "/temp <value> (0.0..2.0)",
        "memory" => "/memory",
        "diag" => "/diag",
        _ => "/help",
    }
}

fn no_args(command: &'static str, args: &[&str]) -> Result<(), CommandError> {
    if let Some(extra) = args.first() {
        return Err(CommandError::UnexpectedArgument {
            command,
            argument: String::from(*extra),
            usage: usage_for(command),
        });
    }
    Ok(())
}

fn one_arg<'a>(command: &'static str, args: &'a [&'a str]) -> Result<&'a str, CommandError> {
    match args {
        [] => Err(CommandError::MissingArgument {
            command,
            usage: usage_for(command),
        }),
        [arg] => Ok(*arg),
        [_, extra, ..] => Err(CommandError::UnexpectedArgument {
            command,
            argument: String::from(*extra),
            usage: usage_for(command),
        }),
    }
}

fn optional_arg<'a>(
    command: &'static str,
    args: &'a [&'a str],
) -> Result<Option<&'a str>, CommandError> {
    match args {
        [] => Ok(None),
        [arg] => Ok(Some(*arg)),
        [_, extra, ..] => Err(CommandError::UnexpectedArgument {
            command,
            argument: String::from(*extra),
            usage: usage_for(command),
        }),
    }
}

fn parse_u32(
    command: &'static str,
    arg: &str,
    min: u32,
    max: u32,
    min_str: &'static str,
    max_str: &'static str,
    expected: &'static str,
) -> Result<u32, CommandError> {
    if arg.is_empty() || !arg.bytes().all(|b| b.is_ascii_digit()) {
        return Err(CommandError::InvalidArgument {
            command,
            argument: String::from(arg),
            expected,
        });
    }
    let value = match arg.parse::<u32>() {
        Ok(v) => v,
        // Only overflow/range failure is possible after the digit check.
        Err(_) => {
            return Err(CommandError::OutOfRange {
                command,
                argument: String::from(arg),
                min: min_str,
                max: max_str,
            })
        }
    };
    if value < min || value > max {
        return Err(CommandError::OutOfRange {
            command,
            argument: String::from(arg),
            min: min_str,
            max: max_str,
        });
    }
    Ok(value)
}

fn parse_temperature(arg: &str) -> Result<f32, CommandError> {
    let expected = "a decimal number between 0.0 and 2.0 (for example /temp 0.7)";
    let bytes = arg.as_bytes();
    if bytes.is_empty() || !arg.is_ascii() {
        return Err(CommandError::InvalidArgument {
            command: "temp",
            argument: String::from(arg),
            expected,
        });
    }
    let mut dot_seen = false;
    let mut digit_seen = false;
    let mut frac_digits = 0usize;
    for &b in bytes {
        if b.is_ascii_digit() {
            digit_seen = true;
            if dot_seen {
                frac_digits += 1;
            }
        } else if b == b'.' && !dot_seen && digit_seen {
            dot_seen = true;
        } else {
            return Err(CommandError::InvalidArgument {
                command: "temp",
                argument: String::from(arg),
                expected,
            });
        }
    }
    if !digit_seen || (dot_seen && frac_digits == 0) {
        return Err(CommandError::InvalidArgument {
            command: "temp",
            argument: String::from(arg),
            expected,
        });
    }
    let value = match arg.parse::<f32>() {
        Ok(v) if v.is_finite() => v,
        _ => {
            return Err(CommandError::InvalidArgument {
                command: "temp",
                argument: String::from(arg),
                expected,
            })
        }
    };
    if !(MIN_TEMPERATURE..=MAX_TEMPERATURE).contains(&value) {
        return Err(CommandError::OutOfRange {
            command: "temp",
            argument: String::from(arg),
            min: "0.0",
            max: "2.0",
        });
    }
    Ok(value)
}

fn parse_name(
    command: &'static str,
    arg: &str,
    expected: &'static str,
) -> Result<String, CommandError> {
    if arg.is_empty() || arg.chars().count() > MAX_NAME_CHARS || arg.chars().any(|c| c.is_control())
    {
        return Err(CommandError::InvalidArgument {
            command,
            argument: String::from(arg),
            expected,
        });
    }
    Ok(String::from(arg))
}

/// Parses one command line. Never executes anything.
pub fn parse(input: &str) -> Result<Command, CommandError> {
    if input.len() > MAX_COMMAND_LEN {
        return Err(CommandError::TooLong {
            max_bytes: MAX_COMMAND_LEN,
        });
    }
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(CommandError::Empty);
    }
    let mut tokens = trimmed.split_whitespace();
    let Some(head) = tokens.next() else {
        return Err(CommandError::Empty);
    };
    if !head.starts_with('/') {
        return Err(CommandError::NotACommand);
    }
    let args: Vec<&str> = tokens.collect();
    // `head` starts with ASCII '/', so slicing from byte 1 is a char boundary.
    let raw_name = &head[1..];
    if raw_name.is_empty() {
        return Err(CommandError::UnknownCommand {
            name: String::from(head),
        });
    }
    let name = raw_name.to_ascii_lowercase();
    match name.as_str() {
        "help" => {
            no_args("help", &args)?;
            Ok(Command::Help)
        }
        "stats" => {
            no_args("stats", &args)?;
            Ok(Command::Stats)
        }
        "bench" => {
            no_args("bench", &args)?;
            Ok(Command::Bench)
        }
        "clear" => {
            no_args("clear", &args)?;
            Ok(Command::Clear)
        }
        "new" => {
            no_args("new", &args)?;
            Ok(Command::New)
        }
        "model" => {
            let arg = optional_arg("model", &args)?;
            let parsed = match arg {
                Some(a) => Some(parse_name(
                    "model",
                    a,
                    "a single model name without control characters",
                )?),
                None => None,
            };
            Ok(Command::Model(parsed))
        }
        "ctx" => {
            let arg = one_arg("ctx", &args)?;
            let tokens = parse_u32(
                "ctx",
                arg,
                MIN_CONTEXT_TOKENS,
                MAX_CONTEXT_TOKENS,
                "32",
                "65536",
                "a whole number of tokens",
            )?;
            Ok(Command::Ctx(tokens))
        }
        "threads" => {
            let arg = one_arg("threads", &args)?;
            let count = parse_u32(
                "threads",
                arg,
                MIN_THREADS,
                MAX_THREADS,
                "1",
                "256",
                "a whole number of worker threads",
            )?;
            Ok(Command::Threads(count))
        }
        "backend" => {
            let arg = optional_arg("backend", &args)?;
            let parsed = match arg {
                Some(a) => Some(parse_name(
                    "backend",
                    a,
                    "a single backend name without control characters",
                )?),
                None => None,
            };
            Ok(Command::Backend(parsed))
        }
        "theme" => {
            let arg = one_arg("theme", &args)?;
            match ThemeId::parse(arg) {
                Some(theme) => Ok(Command::Theme(theme)),
                None => Err(CommandError::UnknownTheme {
                    name: String::from(arg),
                }),
            }
        }
        "temp" => {
            let arg = one_arg("temp", &args)?;
            Ok(Command::Temp(parse_temperature(arg)?))
        }
        "memory" => {
            no_args("memory", &args)?;
            Ok(Command::Memory)
        }
        "diag" => {
            no_args("diag", &args)?;
            Ok(Command::Diag)
        }
        // Everything else (including shell-like names such as /shell or /exec)
        // is reported as unknown with the standard pointer to /help.
        _ => Err(CommandError::UnknownCommand {
            name: format!("/{raw_name}"),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_ok(input: &str) -> Command {
        match parse(input) {
            Ok(cmd) => cmd,
            Err(err) => panic!("expected ok for {input:?}, got {err}"),
        }
    }

    fn parse_err(input: &str) -> CommandError {
        match parse(input) {
            Ok(cmd) => panic!("expected error for {input:?}, got {cmd:?}"),
            Err(err) => err,
        }
    }

    #[test]
    fn parses_every_documented_command() {
        assert_eq!(parse_ok("/help"), Command::Help);
        assert_eq!(parse_ok("/stats"), Command::Stats);
        assert_eq!(parse_ok("/bench"), Command::Bench);
        assert_eq!(parse_ok("/clear"), Command::Clear);
        assert_eq!(parse_ok("/new"), Command::New);
        assert_eq!(parse_ok("/model"), Command::Model(None));
        assert_eq!(
            parse_ok("/model stories15M-q4_0"),
            Command::Model(Some(String::from("stories15M-q4_0")))
        );
        assert_eq!(parse_ok("/ctx 1024"), Command::Ctx(1024));
        assert_eq!(parse_ok("/threads 4"), Command::Threads(4));
        assert_eq!(parse_ok("/backend"), Command::Backend(None));
        assert_eq!(
            parse_ok("/backend aarch64-neon-dotprod"),
            Command::Backend(Some(String::from("aarch64-neon-dotprod")))
        );
        assert_eq!(
            parse_ok("/theme amber"),
            Command::Theme(ThemeId::AmberTerminal)
        );
        assert_eq!(
            parse_ok("/theme phosphor-green"),
            Command::Theme(ThemeId::PhosphorGreen)
        );
        assert_eq!(
            parse_ok("/theme monochrome"),
            Command::Theme(ThemeId::Monochrome)
        );
        assert_eq!(
            parse_ok("/theme cyberpunk"),
            Command::Theme(ThemeId::Cyberpunk)
        );
        match parse_ok("/temp 0.7") {
            Command::Temp(t) => assert!((t - 0.7).abs() < 1e-6, "temp {t}"),
            other => panic!("expected temp, got {other:?}"),
        }
        assert_eq!(parse_ok("/memory"), Command::Memory);
        assert_eq!(parse_ok("/diag"), Command::Diag);
    }

    #[test]
    fn command_names_and_theme_aliases() {
        assert_eq!(parse_ok("/HELP"), Command::Help);
        assert_eq!(parse_ok("  /Stats  "), Command::Stats);
        assert_eq!(parse_ok("/Ctx 256"), Command::Ctx(256));
        assert_eq!(
            parse_ok("/theme GREEN"),
            Command::Theme(ThemeId::PhosphorGreen)
        );
        assert_eq!(
            parse_ok("/theme default"),
            Command::Theme(ThemeId::PhosphorGreen)
        );
        assert_eq!(
            parse_ok("/theme Amber"),
            Command::Theme(ThemeId::AmberTerminal)
        );
        assert_eq!(parse_ok("/theme mono"), Command::Theme(ThemeId::Monochrome));
        assert_eq!(parse_ok("/theme cyber"), Command::Theme(ThemeId::Cyberpunk));
        for theme in ThemeId::ALL {
            assert_eq!(
                parse_ok(&format!("/theme {}", theme.as_str())),
                Command::Theme(theme)
            );
            assert_eq!(ThemeId::parse(theme.as_str()), Some(theme));
        }
    }

    #[test]
    fn numeric_bounds_and_formats() {
        assert_eq!(parse_ok("/ctx 32"), Command::Ctx(MIN_CONTEXT_TOKENS));
        assert_eq!(parse_ok("/ctx 65536"), Command::Ctx(MAX_CONTEXT_TOKENS));
        assert_eq!(
            parse_err("/ctx 31"),
            CommandError::OutOfRange {
                command: "ctx",
                argument: String::from("31"),
                min: "32",
                max: "65536"
            }
        );
        assert_eq!(
            parse_err("/ctx 65537"),
            CommandError::OutOfRange {
                command: "ctx",
                argument: String::from("65537"),
                min: "32",
                max: "65536"
            }
        );
        assert_eq!(
            parse_err("/ctx 999999999999999999999999999"),
            CommandError::OutOfRange {
                command: "ctx",
                argument: String::from("999999999999999999999999999"),
                min: "32",
                max: "65536"
            }
        );
        assert_eq!(parse_ok("/threads 1"), Command::Threads(1));
        assert_eq!(parse_ok("/threads 256"), Command::Threads(256));
        assert!(matches!(
            parse_err("/threads 0"),
            CommandError::OutOfRange {
                command: "threads",
                ..
            }
        ));
        assert!(matches!(
            parse_err("/threads 257"),
            CommandError::OutOfRange {
                command: "threads",
                ..
            }
        ));
        for ok in [
            "/temp 0",
            "/temp 0.0",
            "/temp 0.7",
            "/temp 1.25",
            "/temp 2",
            "/temp 2.00",
        ] {
            assert!(matches!(parse_ok(ok), Command::Temp(_)), "{ok}");
        }
        for bad in [
            "/temp",
            "/temp -0.1",
            "/temp 2.01",
            "/temp 3",
            "/temp 0.",
            "/temp .5",
            "/temp 1e0",
            "/temp NaN",
            "/temp inf",
            "/temp 0.5.5",
            "/temp ０.７",
        ] {
            assert!(parse(bad).is_err(), "{bad} should fail");
        }
    }

    #[test]
    fn bad_arguments_are_clear() {
        assert!(matches!(
            parse_err("/help now"),
            CommandError::UnexpectedArgument {
                command: "help",
                ..
            }
        ));
        assert!(matches!(
            parse_err("/stats 1"),
            CommandError::UnexpectedArgument {
                command: "stats",
                ..
            }
        ));
        assert!(matches!(
            parse_err("/ctx"),
            CommandError::MissingArgument { command: "ctx", .. }
        ));
        assert!(matches!(
            parse_err("/ctx 128 extra"),
            CommandError::UnexpectedArgument { command: "ctx", argument, .. } if argument == "extra"
        ));
        assert!(matches!(
            parse_err("/ctx abc"),
            CommandError::InvalidArgument { command: "ctx", .. }
        ));
        assert!(matches!(
            parse_err("/ctx -1"),
            CommandError::InvalidArgument { command: "ctx", .. }
        ));
        assert!(matches!(
            parse_err("/threads many"),
            CommandError::InvalidArgument {
                command: "threads",
                ..
            }
        ));
        assert!(matches!(
            parse_err("/theme"),
            CommandError::MissingArgument {
                command: "theme",
                ..
            }
        ));
        assert_eq!(
            parse_err("/theme neon"),
            CommandError::UnknownTheme {
                name: String::from("neon")
            }
        );
        assert!(matches!(
            parse_err("/model a b"),
            CommandError::UnexpectedArgument {
                command: "model",
                ..
            }
        ));
        assert!(matches!(
            parse_err("/backend a b"),
            CommandError::UnexpectedArgument {
                command: "backend",
                ..
            }
        ));
        assert!(matches!(
            parse_err("/memory now"),
            CommandError::UnexpectedArgument {
                command: "memory",
                ..
            }
        ));
        assert!(matches!(
            parse_err("/diag now"),
            CommandError::UnexpectedArgument {
                command: "diag",
                ..
            }
        ));
    }

    #[test]
    fn unknown_and_non_commands_rejected() {
        assert_eq!(parse_err(""), CommandError::Empty);
        assert_eq!(parse_err("   \t "), CommandError::Empty);
        assert_eq!(parse_err("hello world"), CommandError::NotACommand);
        assert_eq!(parse_err("help"), CommandError::NotACommand);
        assert!(matches!(
            parse_err("/frobnicate"),
            CommandError::UnknownCommand { ref name } if name == "/frobnicate"
        ));
        assert!(matches!(
            parse_err("/"),
            CommandError::UnknownCommand { ref name } if name == "/"
        ));
        assert!(matches!(
            parse_err("/shell"),
            CommandError::UnknownCommand { ref name } if name == "/shell"
        ));
        assert!(matches!(
            parse_err("/sh"),
            CommandError::UnknownCommand { ref name } if name == "/sh"
        ));
        assert!(matches!(
            parse_err("/exec"),
            CommandError::UnknownCommand { ref name } if name == "/exec"
        ));
    }

    #[test]
    fn unicode_input_is_safe() {
        // Unicode whitespace is trimmed and split without panicking.
        assert_eq!(parse_ok("\u{3000}/help\u{00a0}"), Command::Help);
        // Unicode arguments are preserved in name arguments.
        assert_eq!(
            parse_ok("/model モデル-小型"),
            Command::Model(Some(String::from("モデル-小型")))
        );
        assert_eq!(
            parse_ok("/backend arm64-vecteur-é"),
            Command::Backend(Some(String::from("arm64-vecteur-é")))
        );
        // Unicode is rejected clearly where ASCII is required.
        assert!(matches!(
            parse_err("/theme ambré"),
            CommandError::UnknownTheme { ref name } if name == "ambré"
        ));
        assert!(matches!(
            parse_err("/temp ０.７"),
            CommandError::InvalidArgument {
                command: "temp",
                ..
            }
        ));
        assert!(matches!(
            parse_err("/ctx １２３"),
            CommandError::InvalidArgument { command: "ctx", .. }
        ));
        assert!(matches!(
            parse_err("/❓"),
            CommandError::UnknownCommand { .. }
        ));
        // Error rendering must not panic on multi-byte text.
        let _ = format!("{}", parse_err("/theme 日本語"));
        let _ = format!("{}", parse_err("/model/日本 extra"));
    }

    #[test]
    fn overlong_input_is_rejected_without_echo() {
        let overlong = format!("/model {}", "a".repeat(MAX_COMMAND_LEN));
        assert!(overlong.len() > MAX_COMMAND_LEN);
        assert_eq!(
            parse_err(&overlong),
            CommandError::TooLong {
                max_bytes: MAX_COMMAND_LEN
            }
        );
        let unicode_overlong = format!("/model {}", "模".repeat(MAX_COMMAND_LEN));
        assert_eq!(
            parse_err(&unicode_overlong),
            CommandError::TooLong {
                max_bytes: MAX_COMMAND_LEN
            }
        );
        // A long but permitted name argument exceeds the per-argument limit.
        let long_name = format!("/model {}", "x".repeat(MAX_NAME_CHARS + 1));
        assert!(long_name.len() <= MAX_COMMAND_LEN);
        assert!(matches!(
            parse_err(&long_name),
            CommandError::InvalidArgument {
                command: "model",
                ..
            }
        ));
        // Input at the byte limit is accepted (or fails only on its args).
        let max_len = format!("/ctx {}", " ".repeat(MAX_COMMAND_LEN - 5));
        assert_eq!(max_len.len(), MAX_COMMAND_LEN);
        assert!(matches!(
            parse_err(&max_len),
            CommandError::MissingArgument { .. }
        ));
    }

    #[test]
    fn errors_display_clear_messages() {
        let cases = [
            (parse_err(""), "empty"),
            (parse_err("hi"), "not a /command"),
            (parse_err("/bogus"), "unknown command '/bogus'"),
            (parse_err("/ctx"), "/ctx requires an argument"),
            (parse_err("/ctx 1"), "out of range"),
            (parse_err("/ctx abc"), "invalid argument"),
            (parse_err("/theme neon"), "unknown theme 'neon'"),
            (parse_err("/temp 9"), "out of range"),
            (parse_err("/help x"), "unexpected argument 'x'"),
            (
                parse_err(&format!("/model {}", "a".repeat(300))),
                "too long",
            ),
        ];
        for (err, needle) in cases {
            let text = format!("{err}");
            assert!(
                text.contains(needle),
                "error text {text:?} does not contain {needle:?}"
            );
        }
    }

    #[test]
    fn help_text_lists_all_commands() {
        for name in [
            "/help", "/stats", "/bench", "/clear", "/new", "/model", "/ctx", "/threads",
            "/backend", "/theme", "/temp", "/memory", "/diag",
        ] {
            assert!(HELP_TEXT.contains(name), "HELP_TEXT missing {name}");
        }
        assert!(!HELP_TEXT.contains("/shell"));
    }

    #[test]
    fn command_name_matches_parse_target() {
        let samples = [
            ("/help", "help"),
            ("/stats", "stats"),
            ("/bench", "bench"),
            ("/clear", "clear"),
            ("/new", "new"),
            ("/model m", "model"),
            ("/ctx 128", "ctx"),
            ("/threads 2", "threads"),
            ("/backend cpu", "backend"),
            ("/theme amber", "theme"),
            ("/temp 0.5", "temp"),
            ("/memory", "memory"),
            ("/diag", "diag"),
        ];
        for (input, expected) in samples {
            assert_eq!(parse_ok(input).name(), expected);
        }
    }
}
