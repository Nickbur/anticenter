//! Whether a newer version is out, and how far it is on its way here (AC40).

use super::clock::time_text;
use jiff::civil::{Date, DateTime};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Updates {
    /// This version is the latest, as of the last question.
    Latest(Option<DateTime>),
    Asking,
    /// The version that is out.
    Found(String),
    /// How much of it is here, in percent.
    Loading(String, u8),
    /// It is here and takes the place of this one when the browser starts again.
    Ready(String),
    /// Nobody answered.
    Failed,
}

impl Default for Updates {
    fn default() -> Updates {
        Updates::Latest(None)
    }
}

impl Updates {
    /// What the settings say about it.
    pub fn line(&self, today: Date) -> String {
        match self {
            Updates::Latest(None) => "Not checked yet".into(),
            Updates::Latest(Some(at)) => {
                let day = match today.since(at.date()).map(|span| span.get_days()) {
                    Ok(0) => "today".to_string(),
                    Ok(1) => "yesterday".to_string(),
                    _ => at.date().strftime("%-d %B").to_string(),
                };
                format!("Up to date, checked {day} at {}", time_text(*at))
            }
            Updates::Asking => "Checking...".into(),
            Updates::Found(version) => format!("Version {version} is out"),
            Updates::Loading(version, share) => format!("Downloading version {version}: {share}%"),
            Updates::Ready(version) => {
                format!("Version {version} is ready and starts the next time you open Anticenter")
            }
            Updates::Failed => "Couldn't check for updates: no connection. Try again later.".into(),
        }
    }

    /// The version that is out and waits for the owner: to be installed, or for
    /// the browser to start again.
    pub fn waiting(&self) -> Option<&str> {
        match self {
            Updates::Found(version) | Updates::Ready(version) => Some(version),
            _ => None,
        }
    }

    pub fn is_busy(&self) -> bool {
        matches!(self, Updates::Asking | Updates::Loading(..))
    }
}

/// The version that is out, if it is newer than this one. The prototype asks
/// nobody: only the demo has one.
pub fn newer_version() -> Option<&'static str> {
    cfg!(debug_assertions).then_some("0.2.0")
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::datetime;

    #[test]
    fn every_state_is_said_in_a_line() {
        let now = datetime(2026, 12, 21, 11, 20, 0, 0);
        let line = |updates: Updates| updates.line(now.date());
        let checked = |day, hour| Some(datetime(2026, 12, day, hour, 5, 0, 0));
        assert_eq!(line(Updates::default()), "Not checked yet");
        assert_eq!(
            line(Updates::Latest(checked(21, 9))),
            "Up to date, checked today at 9:05"
        );
        assert_eq!(
            line(Updates::Latest(checked(20, 21))),
            "Up to date, checked yesterday at 21:05"
        );
        assert_eq!(
            line(Updates::Latest(checked(12, 8))),
            "Up to date, checked 12 December at 8:05"
        );
        assert_eq!(line(Updates::Found("0.2.0".into())), "Version 0.2.0 is out");
        assert_eq!(
            line(Updates::Loading("0.2.0".into(), 42)),
            "Downloading version 0.2.0: 42%"
        );
        assert_eq!(
            line(Updates::Ready("0.2.0".into())),
            "Version 0.2.0 is ready and starts the next time you open Anticenter"
        );
        assert!(line(Updates::Failed).starts_with("Couldn't check"));
    }

    #[test]
    fn a_version_waits_before_and_after_its_download() {
        for waits in [
            Updates::Found("0.2.0".into()),
            Updates::Ready("0.2.0".into()),
        ] {
            assert_eq!(waits.waiting(), Some("0.2.0"));
        }
        assert_eq!(Updates::Loading("0.2.0".into(), 5).waiting(), None);
        assert!(Updates::Asking.is_busy() && !Updates::Failed.is_busy());
        assert_ne!(newer_version(), Some(env!("CARGO_PKG_VERSION")));
    }
}
