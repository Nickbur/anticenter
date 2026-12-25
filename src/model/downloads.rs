//! Files being downloaded and the ones that were, newest first.

use super::clock;
use super::history::Entry;
use jiff::civil::{Date, DateTime};

/// Speed of a download that starts again.
const RETRY_SPEED: u64 = 1_000_000;

/// "today at 10:42", "yesterday at 18:05", "4 days ago".
fn when_text(at: DateTime, today: Date) -> String {
    match clock::days_between(at.date(), today) {
        0 => format!("today at {}", clock::time_text(at)),
        1 => format!("yesterday at {}", clock::time_text(at)),
        days => format!("{days} days ago"),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Bytes so far and bytes per second.
    Running {
        received: u64,
        speed: u64,
    },
    /// When the file was complete.
    Done {
        at: DateTime,
    },
    Failed(&'static str),
    Cancelled,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Download {
    pub id: u64,
    pub name: String,
    pub address: String,
    pub size: u64,
    /// When it was asked for: the day of a download that has no end.
    pub started: DateTime,
    pub state: State,
    /// The private window it came from, while that window is open.
    pub private_from: Option<u64>,
}

impl Download {
    pub fn is_running(&self) -> bool {
        matches!(self.state, State::Running { .. })
    }

    /// The day the list puts it under.
    pub fn when(&self) -> DateTime {
        match self.state {
            State::Done { at } => at,
            _ => self.started,
        }
    }

    /// The line under the name in the popover: progress, size and time, or
    /// what went wrong.
    pub fn status(&self, today: Date) -> String {
        self.line(|at| when_text(at, today))
    }

    /// The same under the heading of a day: the time is enough.
    pub fn page_status(&self) -> String {
        self.line(clock::time_text)
    }

    fn line(&self, done: impl Fn(DateTime) -> String) -> String {
        let line = self.state_line(done);
        if self.private_from.is_some() {
            format!("{line}, from a private window")
        } else {
            line
        }
    }

    fn state_line(&self, done: impl Fn(DateTime) -> String) -> String {
        match self.state {
            State::Running { received, speed } => format!(
                "{}, {}, {}",
                progress_text(received, self.size),
                speed_text(speed),
                time_left_text(self.size.saturating_sub(received), speed)
            ),
            State::Done { at } => format!("{}, {}", size_text(self.size), done(at)),
            State::Failed(reason) => format!("Failed: {reason}"),
            State::Cancelled => "Cancelled".into(),
        }
    }
}

const KB: f64 = 1024.0;
const MB: f64 = KB * 1024.0;

/// "18 KB", "2.4 MB".
pub fn size_text(bytes: u64) -> String {
    let bytes = bytes as f64;
    if bytes >= MB {
        format!("{:.1} MB", bytes / MB)
    } else if bytes >= KB {
        format!("{:.0} KB", bytes / KB)
    } else {
        format!("{bytes:.0} B")
    }
}

/// "3.1 of 5.0 MB": both numbers in the unit of the whole.
fn progress_text(received: u64, size: u64) -> String {
    let (unit, divisor, digits) = if size as f64 >= MB {
        ("MB", MB, 1)
    } else {
        ("KB", KB, 0)
    };
    format!(
        "{:.digits$} of {:.digits$} {unit}",
        received as f64 / divisor,
        size as f64 / divisor
    )
}

pub fn speed_text(speed: u64) -> String {
    format!("{}/s", size_text(speed))
}

fn time_left_text(left: u64, speed: u64) -> String {
    let seconds = left.div_ceil(speed.max(1)).max(1);
    let (count, unit) = match seconds {
        0..=59 => (seconds, "second"),
        60..=3599 => (seconds.div_ceil(60), "minute"),
        _ => (seconds.div_ceil(3600), "hour"),
    };
    let plural = if count == 1 { "" } else { "s" };
    format!("{count} {unit}{plural} left")
}

/// The downloads of one day, newest first.
#[derive(Debug)]
pub struct Day<'a> {
    pub date: Date,
    pub items: Vec<&'a Download>,
}

#[derive(Clone, Debug, Default)]
pub struct Downloads {
    list: Vec<Download>,
}

impl Downloads {
    /// `list` comes newest first.
    pub fn new(list: Vec<Download>) -> Downloads {
        Downloads { list }
    }

    pub fn list(&self) -> &[Download] {
        &self.list
    }

    /// The `count` newest.
    pub fn newest(&self, count: usize) -> &[Download] {
        &self.list[..count.min(self.list.len())]
    }

    pub fn any_running(&self) -> bool {
        self.list.iter().any(Download::is_running)
    }

    /// How far the running downloads are together, from 0 to 1.
    pub fn progress(&self) -> Option<f32> {
        let (received, size) = self
            .list
            .iter()
            .filter_map(|download| match download.state {
                State::Running { received, .. } => Some((received, download.size)),
                _ => None,
            })
            .fold((0, 0), |(r, s), (received, size)| (r + received, s + size));
        (size > 0).then_some(received as f32 / size as f32)
    }

    /// Lets `milliseconds` pass: the running downloads receive and may end,
    /// stamped with `now`.
    pub fn advance(&mut self, milliseconds: u64, now: DateTime) {
        let at = now;
        for download in &mut self.list {
            let State::Running { received, speed } = download.state else {
                continue;
            };
            let received = received + speed * milliseconds / 1000;
            download.state = if received >= download.size {
                State::Done { at }
            } else {
                State::Running { received, speed }
            };
        }
    }

    pub fn cancel(&mut self, id: u64) {
        if let Some(download) = self.get_mut(id).filter(|download| download.is_running()) {
            download.state = State::Cancelled;
        }
    }

    /// Starts a failed or cancelled download again from the beginning.
    pub fn retry(&mut self, id: u64) {
        let Some(download) = self.get_mut(id) else {
            return;
        };
        if matches!(download.state, State::Failed(_) | State::Cancelled) {
            download.state = State::Running {
                received: 0,
                speed: RETRY_SPEED,
            };
        }
    }

    /// Puts a download of the private window `window` first in the list. It
    /// carries the mark of that window until the window is closed.
    pub fn start_private(&mut self, window: u64, mut download: Download) {
        download.private_from = Some(window);
        self.list.insert(0, download);
    }

    /// The private window `window` was closed: its downloads stay, without
    /// the mark.
    pub fn end_private(&mut self, window: u64) {
        for download in &mut self.list {
            if download.private_from == Some(window) {
                download.private_from = None;
            }
        }
    }

    /// Takes the entry off the list; the file stays where it is.
    pub fn remove(&mut self, id: u64) {
        self.list.retain(|download| download.id != id);
    }

    /// Whether some entry has ended, one way or another.
    pub fn any_finished(&self) -> bool {
        self.list.iter().any(|download| !download.is_running())
    }

    /// Takes every entry that is not running off the list.
    pub fn clear_finished(&mut self) {
        self.list.retain(Download::is_running);
    }

    /// The downloads whose name or address match `query`, by day.
    pub fn days(&self, query: &str) -> Vec<Day<'_>> {
        let mut days: Vec<Day> = Vec::new();
        for download in self
            .list
            .iter()
            .filter(|download| Entry::new(&download.name, &download.address).matches(query))
        {
            let date = download.when().date();
            match days.last_mut() {
                Some(day) if day.date == date => day.items.push(download),
                _ => days.push(Day {
                    date,
                    items: vec![download],
                }),
            }
        }
        days
    }

    fn get_mut(&mut self, id: u64) -> Option<&mut Download> {
        self.list.iter_mut().find(|download| download.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use jiff::civil::{date, datetime};

    const MIB: u64 = 1024 * 1024;
    const NOW: DateTime = datetime(2026, 12, 21, 11, 20, 0, 0);
    const TODAY: Date = date(2026, 12, 21);

    fn download(id: u64, size: u64, state: State) -> Download {
        Download {
            id,
            name: format!("file-{id}.pdf"),
            address: format!("https://files.example/{id}"),
            size,
            started: NOW,
            state,
            private_from: None,
        }
    }

    fn running(id: u64) -> Download {
        download(
            id,
            5 * MIB,
            State::Running {
                received: MIB * 31 / 10,
                speed: MIB * 12 / 10,
            },
        )
    }

    #[test]
    fn a_private_download_carries_its_window_until_the_window_closes() {
        let mut downloads = Downloads::new(vec![download(1, MIB, State::Cancelled)]);
        downloads.start_private(7, running(2));
        downloads.start_private(8, running(3));
        let line = |downloads: &Downloads, id| {
            let found = downloads.list().iter().find(|d| d.id == id).unwrap();
            found.status(TODAY)
        };
        assert_eq!(downloads.list()[0].id, 3, "newest first");
        assert!(line(&downloads, 2).ends_with(", from a private window"));
        assert_eq!(line(&downloads, 1), "Cancelled");
        downloads.end_private(7);
        assert!(!line(&downloads, 2).contains("private"));
        assert!(
            line(&downloads, 3).contains("private"),
            "the other window is open"
        );
        assert_eq!(downloads.list().len(), 3, "the downloads stay in the list");
    }

    #[test]
    fn sizes_are_written_in_the_unit_that_fits() {
        assert_eq!(size_text(512), "512 B");
        assert_eq!(size_text(18 * 1024), "18 KB");
        assert_eq!(size_text(MIB * 24 / 10), "2.4 MB");
        assert_eq!(progress_text(MIB * 31 / 10, 5 * MIB), "3.1 of 5.0 MB");
        assert_eq!(progress_text(4 * 1024, 18 * 1024), "4 of 18 KB");
    }

    #[test]
    fn the_time_left_is_rounded_up_and_has_its_plural() {
        assert_eq!(
            time_left_text(MIB * 19 / 10, MIB * 12 / 10),
            "2 seconds left"
        );
        assert_eq!(time_left_text(1, 1000), "1 second left");
        assert_eq!(time_left_text(0, 1000), "1 second left");
        assert_eq!(time_left_text(150_000, 1000), "3 minutes left");
        assert_eq!(time_left_text(60_000, 1000), "1 minute left");
        assert_eq!(time_left_text(7_200_000, 1000), "2 hours left");
        assert_eq!(time_left_text(10, 0), "10 seconds left");
    }

    fn done_at(day: i8, hour: i8, minute: i8) -> State {
        State::Done {
            at: datetime(2026, 12, day, hour, minute, 0, 0),
        }
    }

    #[test]
    fn every_state_has_its_line() {
        assert_eq!(
            running(1).status(TODAY),
            "3.1 of 5.0 MB, 1.2 MB/s, 2 seconds left"
        );
        assert_eq!(
            download(2, 18 * 1024, done_at(21, 10, 5)).status(TODAY),
            "18 KB, today at 10:05"
        );
        assert_eq!(
            download(3, MIB, done_at(20, 10, 5)).status(TODAY),
            "1.0 MB, yesterday at 10:05"
        );
        assert_eq!(
            download(4, MIB, done_at(17, 10, 5)).status(TODAY),
            "1.0 MB, 4 days ago"
        );
        assert_eq!(
            download(5, MIB, State::Failed("the connection was lost")).status(TODAY),
            "Failed: the connection was lost"
        );
        assert_eq!(
            download(6, MIB, State::Cancelled).status(TODAY),
            "Cancelled"
        );
    }

    #[test]
    fn under_a_day_heading_the_time_is_enough() {
        assert_eq!(
            download(2, 18 * 1024, done_at(17, 9, 5)).page_status(),
            "18 KB, 9:05"
        );
        assert_eq!(running(1).page_status(), running(1).status(TODAY));
        assert_eq!(
            download(6, MIB, State::Cancelled).page_status(),
            "Cancelled"
        );
    }

    #[test]
    fn a_running_download_receives_and_ends_as_done_at_the_clock() {
        let mut downloads = Downloads::new(vec![running(1)]);
        let at = datetime(2026, 12, 21, 10, 43, 0, 0);
        assert!(downloads.any_running());
        downloads.advance(1000, at);
        assert!(downloads.any_running());
        assert_eq!(
            downloads.list()[0].status(TODAY),
            "4.3 of 5.0 MB, 1.2 MB/s, 1 second left"
        );
        downloads.advance(1000, at);
        assert!(!downloads.any_running());
        assert_eq!(downloads.list()[0].state, State::Done { at });
        assert_eq!(downloads.progress(), None);
    }

    #[test]
    fn progress_is_the_share_of_the_running_ones() {
        let mut downloads = Downloads::new(vec![running(1)]);
        let share = downloads.progress().unwrap();
        assert!((share - 0.62).abs() < 0.001, "{share}");
        downloads.cancel(1);
        assert_eq!(downloads.progress(), None);
    }

    #[test]
    fn cancel_and_retry_only_touch_what_they_fit() {
        let done = done_at(21, 9, 0);
        let mut downloads = Downloads::new(vec![
            running(1),
            download(2, MIB, State::Failed("the connection was lost")),
            download(3, MIB, done),
        ]);
        downloads.cancel(1);
        downloads.cancel(3);
        downloads.cancel(99);
        assert_eq!(downloads.list()[0].state, State::Cancelled);
        assert_eq!(downloads.list()[2].state, done);
        downloads.retry(1);
        downloads.retry(2);
        downloads.retry(3);
        downloads.retry(99);
        for at in [0, 1] {
            assert_eq!(
                downloads.list()[at].state,
                State::Running {
                    received: 0,
                    speed: RETRY_SPEED
                }
            );
        }
        assert_eq!(downloads.list()[2].state, done);
    }

    #[test]
    fn the_newest_are_the_first_ones_and_an_entry_can_be_removed() {
        let mut downloads = Downloads::new((0..7).map(running).collect());
        let ids: Vec<u64> = downloads.newest(5).iter().map(|d| d.id).collect();
        assert_eq!(ids, [0, 1, 2, 3, 4]);
        assert_eq!(Downloads::default().newest(5).len(), 0);
        downloads.remove(0);
        assert_eq!(downloads.list().len(), 6);
        assert_eq!(downloads.newest(100).len(), 6);
    }

    #[test]
    fn clearing_the_finished_keeps_what_still_runs() {
        let mut downloads = Downloads::new(vec![
            running(1),
            download(2, MIB, done_at(21, 9, 0)),
            download(3, MIB, State::Failed("the connection was lost")),
            download(4, MIB, State::Cancelled),
        ]);
        assert!(downloads.any_finished());
        downloads.clear_finished();
        let ids: Vec<u64> = downloads.list().iter().map(|d| d.id).collect();
        assert_eq!(ids, [1]);
        assert!(!downloads.any_finished());
        assert!(!Downloads::default().any_finished());
    }

    #[test]
    fn the_days_follow_the_end_of_a_download_or_its_start_and_a_search_narrows_them() {
        let mut old_failed = download(4, MIB, State::Failed("the connection was lost"));
        old_failed.started = datetime(2026, 12, 18, 20, 0, 0, 0);
        old_failed.name = "telescope-manual.pdf".into();
        let downloads = Downloads::new(vec![
            running(1),
            download(2, MIB, done_at(21, 10, 42)),
            download(3, MIB, done_at(20, 18, 5)),
            old_failed,
        ]);
        let counts: Vec<(Date, usize)> = downloads
            .days("")
            .iter()
            .map(|day| (day.date, day.items.len()))
            .collect();
        assert_eq!(
            counts,
            [(TODAY, 2), (date(2026, 12, 20), 1), (date(2026, 12, 18), 1)]
        );
        let found = downloads.days("telescope");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].items[0].id, 4);
        assert_eq!(downloads.days("files.example/3").len(), 1);
        assert!(downloads.days("tomato").is_empty());
    }
}
