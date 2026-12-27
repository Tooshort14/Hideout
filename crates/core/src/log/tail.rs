//! Follows the log while the game writes it.
//!
//! The game starts a new file every time it opens and renames the old one, so the file is looked up again on every
//! read, and its first line (which carries the time it was opened) says whether it is still the same one.

use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const HEAD: usize = 200;
/// The most read at once, so a huge log doesn't hold everything up.
const BITE: u64 = 4 << 20;

/// Where we are in which file, to carry on after a restart.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Mark {
    pub head: String,
    pub at: u64,
}

pub struct Tail {
    path: PathBuf,
    mark: Mark,
    half: Vec<u8>,
}

#[derive(Debug, Default)]
pub struct Poll {
    pub lines: Vec<String>,
    /// This is another file than last time: the game was started again.
    pub fresh: bool,
    /// There is more to read right away.
    pub more: bool,
    /// When the game last wrote to it.
    pub written: Option<SystemTime>,
}

impl Tail {
    pub fn new(path: impl Into<PathBuf>, mark: Mark) -> Tail {
        Tail { path: path.into(), mark, half: Vec::new() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The place up to which every whole line was handed out.
    pub fn mark(&self) -> Mark {
        Mark { head: self.mark.head.clone(), at: self.mark.at - self.half.len() as u64 }
    }

    /// New whole lines since the last call. A missing file is no error: the game may not have run yet.
    pub fn poll(&mut self) -> io::Result<Poll> {
        let mut file = match File::open(&self.path) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Poll::default()),
            Err(e) => return Err(e),
        };
        let meta = file.metadata()?;
        let mut head = vec![0; HEAD];
        let mut got = 0;
        while got < HEAD {
            match file.read(&mut head[got..])? {
                0 => break,
                n => got += n,
            }
        }
        head.truncate(got);
        let Some(line_end) = head.iter().position(|b| *b == b'\n').or((got == HEAD).then_some(got)) else {
            // Not even its first line is complete yet.
            return Ok(Poll { written: meta.modified().ok(), ..Poll::default() });
        };
        let head = String::from_utf8_lossy(&head[..line_end]).trim().to_string();
        let mut poll = Poll { written: meta.modified().ok(), ..Poll::default() };
        if head != self.mark.head || meta.len() < self.mark.at {
            poll.fresh = true;
            self.mark = Mark { head, at: 0 };
            self.half.clear();
        }
        let left = meta.len() - self.mark.at;
        if left == 0 {
            return Ok(poll);
        }
        file.seek(SeekFrom::Start(self.mark.at))?;
        let mut bytes = std::mem::take(&mut self.half);
        let read = file.take(BITE).read_to_end(&mut bytes)? as u64;
        self.mark.at += read;
        poll.more = left > read;
        let whole = bytes.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
        self.half = bytes.split_off(whole);
        poll.lines = String::from_utf8_lossy(&bytes).lines().map(|l| l.trim_start_matches('\u{feff}').to_string()).collect();
        Ok(poll)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn write(path: &Path, text: &str, append: bool) {
        let mut f = std::fs::OpenOptions::new().create(true).write(true).append(append).truncate(!append).open(path).unwrap();
        f.write_all(text.as_bytes()).unwrap();
    }

    #[test]
    fn half_a_line_waits() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("UE_game.log");
        let mut t = Tail::new(&p, Mark::default());
        assert!(t.poll().unwrap().lines.is_empty(), "no file yet");
        write(&p, "Log file open, 1\none\ntw", false);
        let poll = t.poll().unwrap();
        assert!(poll.fresh);
        assert_eq!(poll.lines, ["Log file open, 1", "one"]);
        write(&p, "o\nthree\n", true);
        let poll = t.poll().unwrap();
        assert!(!poll.fresh);
        assert_eq!(poll.lines, ["two", "three"]);
        assert!(t.poll().unwrap().lines.is_empty());
    }

    #[test]
    fn a_new_log_starts_over() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("UE_game.log");
        write(&p, "Log file open, 1\none\ntwo\n", false);
        let mut t = Tail::new(&p, Mark::default());
        t.poll().unwrap();
        // The new log is longer than the old one was: only its first line tells them apart.
        std::fs::rename(&p, dir.path().join("UE_game-backup.log")).unwrap();
        assert!(t.poll().unwrap().lines.is_empty());
        write(&p, "Log file open, 2\nfour\nfive\nsix\nseven\n", false);
        let poll = t.poll().unwrap();
        assert!(poll.fresh);
        assert_eq!(poll.lines.len(), 5);
    }

    #[test]
    fn carries_on_after_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("UE_game.log");
        write(&p, "Log file open, 1\none\nha", false);
        let mut t = Tail::new(&p, Mark::default());
        t.poll().unwrap();
        let mark = t.mark();
        write(&p, "lf\nmore\n", true);
        let mut again = Tail::new(&p, mark);
        let poll = again.poll().unwrap();
        assert!(!poll.fresh);
        assert_eq!(poll.lines, ["half", "more"]);
    }

    #[test]
    fn big_logs_come_in_bites() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("UE_game.log");
        let line = "x".repeat(99) + "\n";
        write(&p, &("Log file open, 1\n".to_string() + &line.repeat(100_000)), false);
        let mut t = Tail::new(&p, Mark::default());
        let (mut n, mut rounds) = (0, 0);
        loop {
            let poll = t.poll().unwrap();
            assert!(poll.lines.iter().skip(usize::from(rounds == 0)).all(|l| l.len() == 99));
            n += poll.lines.len();
            rounds += 1;
            if !poll.more {
                break;
            }
        }
        assert_eq!(n, 100_001);
        assert!(rounds > 1);
    }
}
