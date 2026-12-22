//! Reading and appending the plain-text logs in the CHAMP logs folder.

use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::Path;

/// How much of a log's end is read. Logs can grow far beyond what needs reading.
pub(crate) const LOG_TAIL_BYTES: u64 = 64 * 1024;

/// Best-effort append: a log that cannot be written must not fail the operation.
pub(crate) fn append_line(log_path: &Path, line: &str) {
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log_path) {
        let _ = writeln!(file, "{line}");
    }
}

/// Call `handle` for each line of a child's output until it ends or `handle`
/// returns false. Lossy: `BufRead::lines` stops at the first line that is not
/// UTF-8, after which the child blocks on a full pipe.
pub(crate) fn for_each_line(output: impl Read, mut handle: impl FnMut(String) -> bool) {
    let mut reader = BufReader::new(output);
    let mut bytes = Vec::new();
    while matches!(reader.read_until(b'\n', &mut bytes), Ok(read) if read > 0) {
        let line = String::from_utf8_lossy(&bytes);
        if !handle(line.trim_end_matches(['\n', '\r']).to_string()) {
            return;
        }
        bytes.clear();
    }
}

/// Read the last lines of a log file without loading the whole file. Lossy, since
/// logs can carry paths in the system code page.
pub(crate) fn read_tail_lines(path: &Path) -> Option<Vec<String>> {
    let mut file = File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let start = len.saturating_sub(LOG_TAIL_BYTES);
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut bytes = Vec::with_capacity((len - start) as usize);
    // A live log keeps growing after `len` was read; stay within the tail.
    file.take(LOG_TAIL_BYTES).read_to_end(&mut bytes).ok()?;

    let text = String::from_utf8_lossy(&bytes);
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    if start > 0 && !lines.is_empty() {
        // The first line is probably cut in half.
        lines.remove(0);
    }
    Some(lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_in_another_encoding_does_not_end_the_reading() {
        let output: &[u8] = b"one\r\n\xa1\xd2 two\n\nlast";
        let mut lines = Vec::new();
        for_each_line(output, |line| {
            lines.push(line);
            true
        });
        assert_eq!(lines.len(), 4, "{lines:?}");
        assert_eq!(lines[0], "one");
        assert!(lines[1].ends_with(" two"));
        assert_eq!(lines[3], "last");
    }
}
