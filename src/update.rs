//! Updates (AC40). Anticenter asks the latest GitHub release for its
//! `latest.json`, downloads the package it names, checks the download against
//! the signing key built into this program and only then puts it in place,
//! where it starts the next time the browser does. It goes online for this
//! once a day with "Update automatically" on, and after "Check now".

use cargo_packager_updater::semver::Version;
use cargo_packager_updater::url::Url;
use cargo_packager_updater::{Config, Error, Update, UpdaterBuilder};
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The manifest the release workflow attaches to every published release.
const ENDPOINT: &str = "https://github.com/Nickbur/anticenter/releases/latest/download/latest.json";
const RELEASES_URL: &str = "https://github.com/Nickbur/anticenter/releases";

/// The public half of the key the release workflow signs packages with
/// (`cargo packager signer`). A download that doesn't match it is rejected.
const PUBLIC_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDZBOThBRjJGOUE4MDgzNkYKUldSdmc0Q2FMNitZYWtzY0Rxb1Z1MmEyR0oxN0F3Q2M3ckZwVWRuOG13UUw3M0Q1bDFUd3Zra0sK";

/// Long enough for a package of some 30 MB on a slow line.
const TIMEOUT: Duration = Duration::from_secs(600);

/// Where updates come from: the release feed, or a test server in tests.
#[derive(Clone)]
pub struct Feed {
    endpoint: Url,
    public_key: String,
}

impl Feed {
    pub fn official() -> Feed {
        Feed {
            endpoint: ENDPOINT.parse().expect("valid update endpoint"),
            public_key: PUBLIC_KEY.into(),
        }
    }
}

/// A newer version, ready to download.
#[derive(Clone, Debug)]
pub struct Available {
    pub version: String,
    update: Update,
}

/// A checked version in the place it starts from: the installer that waits
/// on Windows, the app that took this one's place on macOS.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Staged(PathBuf);

#[cfg(test)]
impl Staged {
    /// A version that stands nowhere, for tests that put nothing in place.
    pub fn nowhere() -> Staged {
        Staged(PathBuf::new())
    }
}

/// The GitHub release page of `version`, with its notes and downloads.
pub fn release_page(version: &str) -> String {
    format!("{RELEASES_URL}/tag/v{version}")
}

/// Ask the feed whether a version newer than `current` is out.
pub fn check(feed: &Feed, current: &str) -> Result<Option<Available>, String> {
    let asked = || -> Result<Option<Update>, Error> {
        let version: Version = current.parse()?;
        let config = Config {
            endpoints: vec![feed.endpoint.clone()],
            pubkey: feed.public_key.clone(),
            windows: None,
        };
        UpdaterBuilder::new(version, config)
            .header("User-Agent", format!("anticenter/{current}"))?
            .timeout(TIMEOUT)
            .build()?
            .check()
    };
    let found = asked().map_err(|e| describe(&e))?;
    Ok(found.map(|update| Available {
        version: update.version.clone(),
        update,
    }))
}

/// Download the package; `told` hears how much is there, and of how much. The
/// bytes come back only when their signature matches the built-in key.
pub fn download(available: &Available, told: impl Fn(u64, u64)) -> Result<Vec<u8>, String> {
    let here = Cell::new(0);
    let came = |bytes: usize, all: Option<u64>| {
        here.set(here.get() + bytes as u64);
        told(here.get(), all.unwrap_or_default());
    };
    let downloaded = available.update.download_extended(came, || {});
    downloaded.map_err(|e| describe(&e))
}

/// The library's error in words for the line in Settings: the cases people meet
/// get plain text, anything else keeps the library's message.
fn describe(error: &Error) -> String {
    match error {
        Error::ReleaseNotFound => "GitHub has no release to compare with".into(),
        Error::Reqwest(e) if e.is_timeout() => "GitHub took too long to answer".into(),
        Error::Reqwest(e) if e.is_connect() => "no connection to GitHub".into(),
        Error::Minisign(_) => {
            "the download isn't signed with our key, so it was not installed".into()
        }
        other => other.to_string(),
    }
}

/// Whether the running copy can replace itself: one put there by the installer
/// on Windows, or an `Anticenter.app` on macOS. A portable copy, a package
/// manager's and a build from source update the way they were installed.
pub fn can_install() -> bool {
    !cfg!(debug_assertions)
        && std::env::current_exe().is_ok_and(|exe| platform::installed_by_installer(&exe))
}

/// Whether `exe` sits directly in `dir`. Windows paths compare without case.
#[cfg(any(windows, test))]
fn exe_in_dir(exe: &Path, dir: &Path) -> bool {
    let Some(parent) = exe.parent() else {
        return false;
    };
    let plain = |path: &Path| {
        let text = path.to_string_lossy().replace('\\', "/");
        let text = text.trim_end_matches('/').to_string();
        if cfg!(windows) {
            text.to_lowercase()
        } else {
            text
        }
    };
    plain(parent) == plain(dir)
}

/// Whether `exe` is the binary inside an `.app` bundle.
#[cfg(any(target_os = "macos", test))]
fn exe_in_app_bundle(exe: &Path) -> bool {
    exe.to_string_lossy()
        .replace('\\', "/")
        .contains(".app/Contents/MacOS/")
}

/// Put the checked package where it starts from, while this copy runs on.
///
/// Windows: the installer waits in the temporary folder for [`finish`].
/// macOS: the new `Anticenter.app` replaces this one right away; the next
/// start opens it.
pub fn stage(available: &Available, bytes: Vec<u8>) -> Result<Staged, String> {
    platform::stage(available, bytes)
}

/// Let the staged version take over as this copy quits; the caller then quits
/// the normal way. With `reopen` the new version opens as soon as this process
/// has ended, as "Restart now" asks.
///
/// Windows: the installer runs in passive mode (`/P`), and with `reopen` it
/// starts Anticenter again when it is done (`/R`). It waits for this copy to
/// end before it copies anything.
/// macOS: the new app is in place already; with `reopen` a helper opens it as
/// soon as this process has exited.
pub fn finish(staged: &Staged, reopen: bool) -> Result<(), String> {
    platform::finish(staged, reopen)
}

#[cfg(windows)]
mod platform {
    use super::{Available, Staged, exe_in_dir};
    use std::path::Path;
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    /// The installer records where it put Anticenter as the default value of
    /// this key; a copy running from anywhere else wasn't installed by it.
    const INSTALL_KEY: &str = r"Software\burakov\Anticenter";

    pub fn installed_by_installer(exe: &Path) -> bool {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(INSTALL_KEY)
            .and_then(|key| key.get_value::<String, _>(""))
            .is_ok_and(|dir| exe_in_dir(exe, Path::new(&dir)))
    }

    pub fn stage(available: &Available, bytes: Vec<u8>) -> Result<Staged, String> {
        let name = format!("anticenter-{}-update.exe", available.version);
        let path = std::env::temp_dir().join(name);
        std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
        Ok(Staged(path))
    }

    pub fn finish(staged: &Staged, reopen: bool) -> Result<(), String> {
        let mut installer = std::process::Command::new(&staged.0);
        installer.arg("/P");
        if reopen {
            installer.arg("/R");
        }
        installer.spawn().map_err(|e| e.to_string())?;
        Ok(())
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::{Available, Staged, exe_in_app_bundle};
    use std::path::Path;

    pub fn installed_by_installer(exe: &Path) -> bool {
        exe_in_app_bundle(exe)
    }

    pub fn stage(available: &Available, bytes: Vec<u8>) -> Result<Staged, String> {
        available.update.install(bytes).map_err(|e| e.to_string())?;
        Ok(Staged(available.update.extract_path.clone()))
    }

    pub fn finish(staged: &Staged, reopen: bool) -> Result<(), String> {
        if !reopen {
            return Ok(());
        }
        // `$0` is the bundle path, passed as an argument so no quoting can break it.
        let script = format!(
            "while kill -0 {} 2>/dev/null; do sleep 0.2; done; open \"$0\"",
            std::process::id()
        );
        std::process::Command::new("/bin/sh")
            .arg("-c")
            .arg(script)
            .arg(&staged.0)
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

/// Anticenter is built for Windows and macOS only; elsewhere it doesn't update.
#[cfg(not(any(windows, target_os = "macos")))]
mod platform {
    use super::{Available, Staged};
    use std::path::Path;

    pub fn installed_by_installer(_exe: &Path) -> bool {
        false
    }

    pub fn stage(_available: &Available, _bytes: Vec<u8>) -> Result<Staged, String> {
        Err("Anticenter can't update itself on this system".into())
    }

    pub fn finish(_staged: &Staged, _reopen: bool) -> Result<(), String> {
        Err("Anticenter can't update itself on this system".into())
    }
}

/// For the tests of the windows.
#[cfg(test)]
pub use tests::{SAMPLE, serve};

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    /// A key made for these tests only (`cargo packager signer generate`, no
    /// password), the signature of [`SAMPLE`] made with it, and the sample.
    const TEST_PUBLIC_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDM2MTg3NjE2RjFGOTU1NUQKUldSZFZmbnhGbllZTnBYWjd6Rjg3aGtaQ0VranBkUnh5M1JMajlLbm1IQzFubzFvSTF1WWt5dVkK";
    const TEST_SIGNATURE: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIGNhcmdvLXBhY2thZ2VyIHNlY3JldCBrZXkKUlVSZFZmbnhGbllZTnB0bmhFeUFjbjBJdFFlWFFiUmkwQ2pTenFqaGFqZXcwNGlOOEZsZUxnM3pHMXZ4NStvVXRwMjRSOEFJWmd1UVhQcTN0clZxa1lHRnVJb0wvRm5kMEFVPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk3OTgyMTUzCWZpbGU6c2FtcGxlLmJpbgpzM2tJL1lHdDhRNWtBQVRib2h2eE9SK2tjamROZ205eVV5OWdjMzNIN3VGcmtqdVBCZlkxb1VHZ2RBQ0JsenRyZ3NNTWx0RmlQRVBPNFNVUUNORFRCQT09Cg==";
    pub const SAMPLE: &[u8] = b"anticenter test package 1.2.0";

    /// Serve `latest.json` of `version`, with `package` as what is downloaded.
    /// Without one there is no release.
    pub fn serve(version: &str, package: Option<&'static [u8]>) -> Feed {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let system = cargo_packager_updater::target().unwrap();
        let manifest = format!(
            r#"{{"version":"{version}","pub_date":"2026-12-23T00:00:00Z","platforms":{{"{system}":{{"url":"{base}/package","signature":"{TEST_SIGNATURE}","format":"nsis"}}}}}}"#
        );
        let status = match package {
            Some(_) => "200 OK",
            None => "404 Not Found",
        };
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { break };
                let mut request = String::new();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                reader.read_line(&mut request).unwrap();
                loop {
                    let mut header = String::new();
                    if reader.read_line(&mut header).unwrap() <= 2 {
                        break;
                    }
                }
                let body: &[u8] = if request.contains("latest.json") {
                    manifest.as_bytes()
                } else {
                    package.unwrap_or_default()
                };
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                stream.write_all(head.as_bytes()).unwrap();
                stream.write_all(body).unwrap();
            }
        });
        Feed {
            endpoint: format!("{base}/latest.json").parse().unwrap(),
            public_key: TEST_PUBLIC_KEY.into(),
        }
    }

    #[test]
    fn a_newer_release_is_found_and_its_download_checked() {
        let feed = serve("1.2.0", Some(SAMPLE));
        let available = check(&feed, "1.0.0").unwrap().expect("1.2.0 is newer");
        assert_eq!(available.version, "1.2.0");
        let heard = Cell::new((0, 0));
        let bytes = download(&available, |done, of| heard.set((done, of))).unwrap();
        assert_eq!(bytes, SAMPLE);
        let length = SAMPLE.len() as u64;
        assert_eq!(heard.get(), (length, length));
        assert!(check(&feed, "1.2.0").unwrap().is_none());
        assert!(check(&feed, "1.3.0").unwrap().is_none(), "no way back");
        assert!(release_page(&available.version).ends_with("/releases/tag/v1.2.0"));
    }

    #[test]
    fn a_changed_download_is_refused() {
        let feed = serve("1.2.0", Some(b"anticenter test package 1.2.0 and more"));
        let available = check(&feed, "1.0.0").unwrap().unwrap();
        let refused = download(&available, |_, _| {}).unwrap_err();
        assert!(refused.contains("isn't signed with our key"), "{refused}");
    }

    #[test]
    fn what_goes_wrong_is_said_in_words() {
        assert_eq!(
            check(&serve("1.2.0", None), "1.0.0").unwrap_err(),
            "GitHub has no release to compare with"
        );
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        drop(listener);
        let feed = Feed {
            endpoint: format!("http://{address}/latest.json").parse().unwrap(),
            public_key: TEST_PUBLIC_KEY.into(),
        };
        assert_eq!(
            check(&feed, "1.0.0").unwrap_err(),
            "no connection to GitHub"
        );
        assert!(check(&feed, "not a version").is_err());
    }

    #[test]
    fn the_official_feed_is_on_github() {
        let feed = Feed::official();
        assert!(feed.endpoint.as_str().starts_with(RELEASES_URL));
        assert!(feed.endpoint.as_str().ends_with("/latest.json"));
        assert!(RELEASES_URL.starts_with(crate::config::REPOSITORY_ADDRESS));
        assert!(!can_install(), "a test build never updates itself");
    }

    #[test]
    fn an_installed_copy_is_known_by_its_folder() {
        let (inside, same, other) = if cfg!(windows) {
            (
                r"C:\Users\olena\AppData\Local\Programs\Anticenter\anticenter.exe",
                r"c:\users\olena\appdata\local\programs\anticenter\",
                r"C:\Users\olena\scoop\apps\anticenter\current",
            )
        } else {
            (
                "/Users/olena/bin/anticenter",
                "/Users/olena/bin/",
                "/Users/olena/Bin",
            )
        };
        assert!(exe_in_dir(Path::new(inside), Path::new(same)));
        assert!(!exe_in_dir(Path::new(inside), Path::new(other)));
        assert!(!exe_in_dir(Path::new(""), Path::new("/")));
        let bundled = "/Applications/Anticenter.app/Contents/MacOS/anticenter";
        assert!(exe_in_app_bundle(Path::new(bundled)));
        assert!(!exe_in_app_bundle(Path::new("/usr/local/bin/anticenter")));
    }
}
