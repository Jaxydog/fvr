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

//! Implements a section that displays an entry's filetype and permissions.

use std::io::{Result, StdoutLock};
use std::path::Path;

use recomposition::filter::Filter;

use super::Section;
use crate::files::{Entry, EntryMetadata};
use crate::{color_bytes, writev};

/// The byte used to represent a block device.
const FILETYPE_FLAG_BLOCK_DEVICE: u8 = b'b';
/// The byte used to represent a character device.
const FILETYPE_FLAG_CHARACTER_DEVICE: u8 = b'c';
/// The byte used to represent a directory.
const FILETYPE_FLAG_DIRECTORY: u8 = b'd';
/// The byte used to represent a pipe.
const FILETYPE_FLAG_FIFO_PIPE: u8 = b'p';
/// The byte used to represent a file.
const FILETYPE_FLAG_FILE: u8 = b'-';
/// The byte used to represent a socket.
const FILETYPE_FLAG_SOCKET: u8 = b's';
/// The byte used to represent a symbolic link.
const FILETYPE_FLAG_SYMBOLIC_LINK: u8 = b'l';
/// The byte used to represent an unknown filetype.
const FILETYPE_FLAG_UNKNOWN: u8 = b'?';
/// The byte used to represent an empty permission.
const PERMISSION_FLAG_EMPTY: u8 = b'-';
/// The byte used to represent an execute permission.
const PERMISSION_FLAG_EXECUTE: u8 = b'x';
/// The byte used to represent a read permission.
const PERMISSION_FLAG_READ: u8 = b'r';
/// The byte used to represent a `setgid` permission.
const PERMISSION_FLAG_SETGID: u8 = b'g';
/// The byte used to represent a `setuid` permission.
const PERMISSION_FLAG_SETUID: u8 = b'u';
/// The byte used to represent a read permission.
const PERMISSION_FLAG_STICKY: u8 = b's';
/// The byte used to represent a write permission.
const PERMISSION_FLAG_WRITE: u8 = b'w';

/// A [`Section`] that writes an entry's filetype and permissions.
#[derive(Clone, Copy, Debug)]
pub struct ModeSection {
    /// Whether to use an extended permission format.
    pub extended: bool,
}

impl ModeSection {
    /// Returns the ASCII flag character for the filetype.
    const fn get_filetype_flag(mode: u32) -> u8 {
        use libc::{S_IFBLK, S_IFCHR, S_IFDIR, S_IFIFO, S_IFLNK, S_IFMT, S_IFREG, S_IFSOCK};

        match mode & S_IFMT {
            S_IFREG => FILETYPE_FLAG_FILE,
            S_IFDIR => FILETYPE_FLAG_DIRECTORY,
            S_IFLNK => FILETYPE_FLAG_SYMBOLIC_LINK,
            S_IFIFO => FILETYPE_FLAG_FIFO_PIPE,
            S_IFSOCK => FILETYPE_FLAG_SOCKET,
            S_IFBLK => FILETYPE_FLAG_BLOCK_DEVICE,
            S_IFCHR => FILETYPE_FLAG_CHARACTER_DEVICE,
            _ => FILETYPE_FLAG_UNKNOWN,
        }
    }

    /// Returns the ASCII flag characters for each permission.
    const fn get_permission_flags(mode: u32) -> [u8; 12] {
        use libc::{
            S_IRGRP, S_IROTH, S_IRUSR, S_ISGID, S_ISUID, S_ISVTX, S_IWGRP, S_IWOTH, S_IWUSR, S_IXGRP, S_IXOTH, S_IXUSR,
        };

        [
            if mode & S_ISUID != 0 { PERMISSION_FLAG_SETUID } else { PERMISSION_FLAG_EMPTY },
            if mode & S_ISGID != 0 { PERMISSION_FLAG_SETGID } else { PERMISSION_FLAG_EMPTY },
            if mode & S_ISVTX != 0 { PERMISSION_FLAG_STICKY } else { PERMISSION_FLAG_EMPTY },
            if mode & S_IRUSR != 0 { PERMISSION_FLAG_READ } else { PERMISSION_FLAG_EMPTY },
            if mode & S_IWUSR != 0 { PERMISSION_FLAG_WRITE } else { PERMISSION_FLAG_EMPTY },
            if mode & S_IXUSR != 0 { PERMISSION_FLAG_EXECUTE } else { PERMISSION_FLAG_EMPTY },
            if mode & S_IRGRP != 0 { PERMISSION_FLAG_READ } else { PERMISSION_FLAG_EMPTY },
            if mode & S_IWGRP != 0 { PERMISSION_FLAG_WRITE } else { PERMISSION_FLAG_EMPTY },
            if mode & S_IXGRP != 0 { PERMISSION_FLAG_EXECUTE } else { PERMISSION_FLAG_EMPTY },
            if mode & S_IROTH != 0 { PERMISSION_FLAG_READ } else { PERMISSION_FLAG_EMPTY },
            if mode & S_IWOTH != 0 { PERMISSION_FLAG_WRITE } else { PERMISSION_FLAG_EMPTY },
            if mode & S_IXOTH != 0 { PERMISSION_FLAG_EXECUTE } else { PERMISSION_FLAG_EMPTY },
        ]
    }
}

impl Section for ModeSection {
    fn write<F>(&self, color: bool, f: &mut StdoutLock<'_>, _: &[&Entry<F>], entry: &Entry<F>) -> Result<()>
    where
        F: Filter<(Box<Path>, EntryMetadata)>,
    {
        let filetype = Self::get_filetype_flag(entry.data.as_ref().map_or_default(|data| data.mode));
        let permissions = Self::get_permission_flags(entry.data.as_ref().map_or_default(|data| data.mode));
        let permissions = if self.extended { &permissions } else { &permissions[3 ..] };

        if !color {
            return writev!(f, [&[b'[', filetype], permissions, b"]"]);
        }

        let mut flag_buffer = Vec::with_capacity((permissions.len() + 1) * 6);

        flag_buffer.extend_from_slice(match filetype {
            FILETYPE_FLAG_DIRECTORY => color_bytes!(BrightBlue),
            FILETYPE_FLAG_SYMBOLIC_LINK => color_bytes!(BrightCyan),
            FILETYPE_FLAG_FIFO_PIPE => color_bytes!(BrightYellow),
            FILETYPE_FLAG_SOCKET => color_bytes!(BrightGreen),
            FILETYPE_FLAG_BLOCK_DEVICE => color_bytes!(BrightRed),
            FILETYPE_FLAG_CHARACTER_DEVICE => color_bytes!(BrightMagenta),
            FILETYPE_FLAG_FILE | FILETYPE_FLAG_UNKNOWN => color_bytes!(BrightBlack),
            _ => unreachable!(),
        });

        flag_buffer.push(filetype);

        for permission in permissions {
            flag_buffer.extend_from_slice(match *permission {
                PERMISSION_FLAG_EMPTY => color_bytes!(BrightBlack),
                PERMISSION_FLAG_READ => color_bytes!(BrightYellow),
                PERMISSION_FLAG_WRITE => color_bytes!(BrightRed),
                PERMISSION_FLAG_EXECUTE => color_bytes!(BrightGreen),
                PERMISSION_FLAG_SETGID => color_bytes!(BrightCyan),
                PERMISSION_FLAG_SETUID => color_bytes!(BrightBlue),
                PERMISSION_FLAG_STICKY => color_bytes!(BrightMagenta),
                _ => unreachable!(),
            });

            flag_buffer.push(*permission);
        }

        writev!(f, [color_bytes!(White), b"[", &flag_buffer, color_bytes!(White), b"]", color_bytes!(Default)])
    }
}
