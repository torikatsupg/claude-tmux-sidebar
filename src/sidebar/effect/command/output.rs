//! Which part of what a command prints counts. The shell prints a marker right before the command, so what
//! its startup files print (`bash -ic`) comes before the marker and is left out.

use std::io::{ErrorKind, Read};
use std::iter;
use std::ops::ControlFlow;
use std::process::ChildStdout;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use rustix::io::ioctl_fionbio;

/// The record separator, which no one prints to a terminal on purpose.
const MARKER: u8 = 0x1e;
/// Put before the command: a fixed text, the same for every command, that prints [`MARKER`] in `sh`,
/// `dash`, `bash` and `zsh`.
pub const MARK_FIRST: &str = "printf '\\036'; ";
/// How much is kept after the marker; the rest is read and dropped, so a command that prints more still
/// ends.
const MAX_OUTPUT: usize = 4096;
const CHUNK: usize = 4096;
const POLL: Duration = Duration::from_millis(10);

/// Reads the output to its end on a thread of its own, and hands over what follows its last marker; `None`
/// when no marker came (the shell failed before the command). At `deadline` it stops reading and closes
/// the pipe without an answer, even while a process outside the command's group still holds the other end.
pub fn read(mut stdout: ChildStdout, deadline: Instant) -> mpsc::Receiver<Option<Vec<u8>>> {
    let (send, receive) = mpsc::channel();
    thread::spawn(move || {
        if ioctl_fionbio(&stdout, true).is_err() {
            return;
        }
        let mut buffer = [0; CHUNK];
        let mut reads = iter::from_fn(|| next(&mut stdout, &mut buffer, deadline));
        let ended = reads.try_fold(None, |kept, read| match read {
            Some(chunk) => ControlFlow::Continue(after_marker(kept, &chunk)),
            None => ControlFlow::Break(kept),
        });
        if let ControlFlow::Break(kept) = ended {
            let _ = send.send(kept);
        }
    });
    receive
}

/// The next bytes, `Some(None)` at the end of the output, `None` once `deadline` has passed.
#[expect(
    clippy::option_option,
    reason = "three outcomes: bytes, the end, out of time"
)]
fn next(stdout: &mut ChildStdout, buffer: &mut [u8], deadline: Instant) -> Option<Option<Vec<u8>>> {
    iter::repeat(())
        .take_while(|()| Instant::now() < deadline)
        .find_map(|()| match stdout.read(buffer) {
            Ok(0) => Some(None),
            Ok(n) => Some(Some(buffer.get(..n).unwrap_or_default().to_vec())),
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => {
                thread::sleep(POLL);
                None
            }
            Err(_) => Some(None),
        })
}

/// What follows the last marker in the output so far, at most [`MAX_OUTPUT`] bytes, after `chunk`.
pub fn after_marker(kept: Option<Vec<u8>>, chunk: &[u8]) -> Option<Vec<u8>> {
    match chunk.iter().rposition(|&b| b == MARKER) {
        Some(i) => Some(capped(Vec::new(), chunk.get(i + 1..).unwrap_or_default())),
        None => kept.map(|kept| capped(kept, chunk)),
    }
}

fn capped(kept: Vec<u8>, more: &[u8]) -> Vec<u8> {
    let room = MAX_OUTPUT.saturating_sub(kept.len());
    kept.into_iter()
        .chain(more.iter().take(room).copied())
        .collect()
}

pub fn last_line(out: &[u8]) -> String {
    String::from_utf8_lossy(out)
        .lines()
        .map(|line| line.trim_end_matches('\r'))
        .rfind(|line| !line.trim().is_empty())
        .unwrap_or_default()
        .to_owned()
}
