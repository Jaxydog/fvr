// SPDX-License-Identifier: GPL-3.0-or-later
//
// Copyright © 2025–2026 Jaxydog
//
// This file is part of fvr.
//
// fvr is free software: you can redistribute it and/or modify it under the terms of the GNU General Public License as
// published by the Free Software Foundation, either version 3 of the License, or (at your option) any later version.
//
// fvr is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License along with fvr. If not,
// see <https://www.gnu.org/licenses/>.

//! Provides the command's arguments and implements a method for parsing them.

use std::num::{IntErrorKind, NonZero};
use std::path::{Path, PathBuf};

use carp::{ArgumentOrPositional, Parser};

use self::model::{Arguments, ListArguments, SubCommand, TreeArguments};
use crate::arguments::model::SortOrderType;
use crate::exit_codes::{ERROR_CLI_USAGE, ERROR_GENERIC, SUCCESS};
use crate::section::mode::ModeSection;
use crate::section::owner::{Format as OwnerFormat, Kind as OwnerKind, OwnerSection};
use crate::section::size::SizeSection;
use crate::section::time::{Format as TimeFormat, Kind as TimeKind, TimeSection};

pub mod model;

/// The text displayed when `--help` is used.
pub const HELP: &str = concat!(
    env!("CARGO_PKG_DESCRIPTION"),
    "\n\nUsage: ",
    env!("CARGO_BIN_NAME"),
    " <subcommand> <arguments>

Subcommands:
  list                          List the contents of one or more directories
  tree                          List the contents of one or more directories in a tree-like view

Arguments:
  -h, --help                    Displays the command's usage
  -V, --version                 Displays the command's version

      --color <choice>          Determines whether the command should output ANSI color codes
                                - default: auto
                                - options: auto, always, never

  -a, --all                     Determines whether hidden files and directories should be displayed

  -e, --exclude <path>          Exclude a path from the command output
  -i, --include <path>          Include a path in the command output

  -r, --resolve-symlinks        Fully resolve symbolic link paths

      --sort <order>            Determines the sorting order of each displayed entry, accepts a comma-separated list
                                - default: directory,file,name
                                - options: name, accessed, created, modified, size, file, symlink, directory, hidden,
                                    reverse-name, reverse-accessed, reverse-created reverse-modified, reverse-size,
                                    reverse-file, reverse-symlink, reverse-directory, reverse-hidden

List Arguments:
  -m, --mode <visibility>       Determines if and how the file mode of each entry is displayed
                                - default: hide
                                - options: hide, show, extended

  -s, --size <visibility>       Determines if and how the size of each entry is displayed
                                - default: hide
                                - options: hide, simple, base-2, base-10

      --created <visibility>    Determines if and how the creation date of each entry is displayed
                                - default: hide
                                - options: hide, simple, iso8601
      --accessed <visibility>   Determines if and how the last access date of each entry is displayed
                                - default: hide
                                - options: hide, simple, iso8601
      --modified <visibility>   Determines if and how the last modification date of each entry is displayed
                                - default: hide
                                - options: hide, simple, iso8601

      --user <visibility>       Display the name of each entry's owner user
                                - default: hide
                                - options: hide, id, name
      --group <visibility>      Display the name of each entry's owner group
                                - default: hide
                                - options: hide, id, name

Tree Arguments:
  -d, --depth <depth>           Determines how many layers deep the tree should display"
);

/// Parses the application's command-line arguments from its invocation.
pub fn parse_arguments() -> Result<Arguments, u8> {
    let arguments: Box<[_]> = std::env::args().skip(1).collect();
    let mut parser = Parser::new(arguments.iter().map(String::as_str));
    let mut arguments = Arguments::default();

    while let Some(argument_or_positional) = match parser.parse_next() {
        Ok(argument_or_positional) => argument_or_positional,
        Err(error) => {
            eprintln!("{error}");

            return Err(ERROR_GENERIC);
        }
    } {
        self::parse_argument(&mut arguments, &mut parser, argument_or_positional)?;
    }

    if arguments.command.is_none() {
        eprintln!("no subcommand was provided");

        return Err(ERROR_CLI_USAGE);
    }

    if arguments.paths.is_empty() {
        match std::env::current_dir().and_then(|v| v.canonicalize()) {
            Ok(path) => arguments.paths.push(path.into_boxed_path()),
            Err(error) => {
                eprintln!("{error}");

                return Err(ERROR_GENERIC);
            }
        }
    }

    Ok(arguments)
}

/// Parses a single command-line argument.
fn parse_argument<'p, I>(
    arguments: &mut Arguments,
    parser: &mut Parser<&'p str, I>,
    argument: ArgumentOrPositional<&'p str>,
) -> Result<(), u8>
where
    I: Iterator<Item = &'p str>,
{
    use carp::Argument::{Long, Short};
    use carp::ArgumentOrPositional::{Argument, Positional};

    match argument {
        Argument(Short('h') | Long("help")) => {
            println!("{HELP}");

            return Err(SUCCESS);
        }
        Argument(Short('V') | Long("version")) => {
            println!("{} v{}", env!("CARGO_BIN_NAME"), env!("CARGO_PKG_VERSION"));

            return Err(SUCCESS);
        }

        Argument(Long("color")) => {
            arguments.color = self::parse_assigned_value(parser, "color preference", |value| match value {
                "auto" => Some(None),
                "always" => Some(Some(true)),
                "never" => Some(Some(false)),
                _ => None,
            })?;
        }

        Argument(Short('a') | Long("all")) => arguments.show_hidden = true,

        Argument(Short('e') | Long("exclude")) => self::parse_inclusion(arguments, parser, true)?,
        Argument(Short('i') | Long("include")) => self::parse_inclusion(arguments, parser, false)?,

        Argument(Short('r') | Long("resolve-symlinks")) => arguments.resolve_symlinks = true,

        Argument(Long("sort")) => self::parse_sort(arguments, parser)?,

        Argument(Short('m') | Long("mode")) if let Some(SubCommand::List(command)) = arguments.command.as_mut() => {
            command.mode = self::parse_assigned_value(parser, "mode visibility", |value| match value {
                "hide" => Some(None),
                "show" => Some(Some(ModeSection { extended: false })),
                "extended" => Some(Some(ModeSection { extended: true })),
                _ => None,
            })?;
        }
        Argument(Short('s') | Long("size")) if let Some(SubCommand::List(command)) = arguments.command.as_mut() => {
            command.size = self::parse_assigned_value(parser, "size visibility", |value| match value {
                "hide" => Some(None),
                "simple" => Some(Some(SizeSection::Simple)),
                "base-2" => Some(Some(SizeSection::Base2)),
                "base-10" => Some(Some(SizeSection::Base10)),
                _ => None,
            })?;
        }

        Argument(Long("created")) if let Some(SubCommand::List(_)) = arguments.command => {
            self::parse_time(arguments, parser, TimeKind::Created)?;
        }
        Argument(Long("accessed")) if let Some(SubCommand::List(_)) = arguments.command => {
            self::parse_time(arguments, parser, TimeKind::Accessed)?;
        }
        Argument(Long("modified")) if let Some(SubCommand::List(_)) = arguments.command => {
            self::parse_time(arguments, parser, TimeKind::Modified)?;
        }

        Argument(Short('u') | Long("user")) if let Some(SubCommand::List(_)) = arguments.command => {
            self::parse_owner(arguments, parser, OwnerKind::User)?;
        }
        Argument(Short('g') | Long("group")) if let Some(SubCommand::List(_)) = arguments.command => {
            self::parse_owner(arguments, parser, OwnerKind::Group)?;
        }

        Argument(Short('d') | Long("depth")) if let Some(SubCommand::Tree(command)) = arguments.command.as_mut() => {
            match self::parse_assigned_value(parser, "traversal depth", Some)?.parse::<NonZero<usize>>().map_or_else(
                |error| if *error.kind() == IntErrorKind::Empty { Ok(None) } else { Err(error) },
                |value| Ok(Some(value)),
            ) {
                Ok(max_depth) => command.max_depth = max_depth,
                Err(error) => {
                    eprintln!("invalid traversal depth: {error}");

                    return Err(ERROR_CLI_USAGE);
                }
            }
        }

        Argument(_) => {
            eprintln!("unexpected argument {argument:?}");

            return Err(ERROR_CLI_USAGE);
        }

        Positional(command) if arguments.command.is_none() => {
            arguments.command = Some(match command {
                "list" => SubCommand::List(ListArguments::default()),
                "tree" => SubCommand::Tree(TreeArguments::default()),
                _ => {
                    eprintln!("unknown subcommand {command:?}");

                    return Err(ERROR_CLI_USAGE);
                }
            });
        }
        Positional(value) => match Path::new(value).canonicalize().map(PathBuf::into_boxed_path) {
            Ok(path) => {
                if !arguments.paths.contains(&path) {
                    arguments.paths.push(path);
                }
            }
            Err(error) => {
                eprintln!("{error}");

                return Err(ERROR_GENERIC);
            }
        },
    }

    Ok(())
}

/// Parse an assigned value into a value of type `T`.
///
/// # Errors
///
/// This function will return an error if parsing fails.
#[inline]
fn parse_assigned_value<'p, I, T, F>(parser: &mut Parser<&'p str, I>, name: &'static str, parse: F) -> Result<T, u8>
where
    I: Iterator<Item = &'p str>,
    F: FnOnce(&'p str) -> Option<T>,
{
    let assigned_value = parser.parse_next_assigned_value().map_err(|error| {
        eprintln!("{error}");

        ERROR_GENERIC
    })?;

    let assigned_value = assigned_value.ok_or_else(|| {
        eprintln!("missing {name}");

        ERROR_CLI_USAGE
    })?;

    parse(assigned_value).ok_or_else(|| {
        eprintln!("invalid {name} {assigned_value:?}");

        ERROR_CLI_USAGE
    })
}

/// Parses the sort command-line argument.
fn parse_sort<'p, I>(arguments: &mut Arguments, parser: &mut Parser<&'p str, I>) -> Result<(), u8>
where
    I: Iterator<Item = &'p str>,
{
    let orderings = self::parse_assigned_value(parser, "sort order", Some)?;

    arguments.sort_order.clear();

    for string in orderings.split(',') {
        let (string, is_reversed) = string.strip_prefix("reverse-").map_or((string, false), |string| (string, true));

        let Some(next) = (match string {
            "name" => Some(SortOrderType::Name),
            "accessed" => Some(SortOrderType::Accessed),
            "created" => Some(SortOrderType::Created),
            "modified" => Some(SortOrderType::Modified),
            "size" => Some(SortOrderType::Size),
            "file" => Some(SortOrderType::File),
            "symlink" => Some(SortOrderType::SymbolicLink),
            "directory" => Some(SortOrderType::Directory),
            "hidden" => Some(SortOrderType::Hidden),
            _ => None,
        }) else {
            eprintln!("invalid sort order {string:?}");

            return Err(ERROR_CLI_USAGE);
        };

        arguments.sort_order.add(next, is_reversed);
    }

    Ok(())
}

/// Parses the created, accessed, and/or modified command-line argument.
fn parse_time<'p, I>(arguments: &mut Arguments, parser: &mut Parser<&'p str, I>, kind: TimeKind) -> Result<(), u8>
where
    I: Iterator<Item = &'p str>,
{
    let Some(SubCommand::List(command)) = arguments.command.as_mut() else {
        unreachable!();
    };

    *(match kind {
        TimeKind::Created => &mut command.created,
        TimeKind::Accessed => &mut command.accessed,
        TimeKind::Modified => &mut command.modified,
    }) = self::parse_assigned_value(parser, "time visibility", |value| match value {
        "hide" => Some(None),
        "simple" => Some(Some(TimeSection { kind, format: TimeFormat::Simple })),
        "iso8601" => Some(Some(TimeSection { kind, format: TimeFormat::Iso8601 })),
        _ => None,
    })?;

    Ok(())
}

/// Parses the user and/or group command-line argument.
fn parse_owner<'p, I>(arguments: &mut Arguments, parser: &mut Parser<&'p str, I>, kind: OwnerKind) -> Result<(), u8>
where
    I: Iterator<Item = &'p str>,
{
    let Some(SubCommand::List(command)) = arguments.command.as_mut() else { unreachable!() };

    *(match kind {
        OwnerKind::User => &mut command.user,
        OwnerKind::Group => &mut command.group,
    }) = self::parse_assigned_value(parser, "owner visibility", |value| match value {
        "hide" => Some(None),
        "id" => Some(Some(OwnerSection { kind, format: OwnerFormat::Identifier })),
        "name" => Some(Some(OwnerSection { kind, format: OwnerFormat::Name })),
        _ => None,
    })?;

    Ok(())
}

/// Parses the include command-line argument.
fn parse_inclusion<'p, I>(arguments: &mut Arguments, parser: &mut Parser<&'p str, I>, invert: bool) -> Result<(), u8>
where
    I: Iterator<Item = &'p str>,
{
    let inclusion_set = if invert {
        arguments.excluded.get_or_insert_default() //
    } else {
        arguments.included.get_or_insert_default()
    };

    inclusion_set.insert(match std::fs::canonicalize(self::parse_assigned_value(parser, "path", Some)?) {
        Ok(path) => path.into_boxed_path(),
        Err(error) => {
            eprintln!("failed to resolve path: {error}");

            return Err(ERROR_GENERIC);
        }
    });

    Ok(())
}
