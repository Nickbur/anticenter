<p align="center">
  <img src="assets/icon.png" width="88" height="88" alt="Anticenter">
</p>

<h1 align="center">Anticenter</h1>

<p align="center">
  A web browser for Windows and macOS with an engine of its own.<br>
  The HTML and CSS parsing, the layout, the painting and the JavaScript are written here, not taken from Chromium,
  WebKit or Gecko.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS-0B1017?style=flat-square" alt="Windows and macOS">
  <img src="https://img.shields.io/badge/license-MIT%20%7C%20Apache--2.0-255EA3?style=flat-square" alt="MIT or Apache-2.0">
</p>

<p align="center">
  <img src="docs/screenshots/browsing-dark.jpg" width="900" alt="A page in the dark theme, with the tabs in a column on the left">
</p>

**Where it stands:** the window is a prototype on example data. The engine isn't written yet, so Anticenter can't open
real sites: the pages in the pictures are drawn in advance. There is no release yet.

Later the same engine becomes the web engine of OMOS, an operating system I'm building.

## What I'm building

- Tabs in a column on the left, in groups with a name and a colour, and the page beside them as a sheet of its own.
- A search engine you choose yourself at the first start: Google, DuckDuckGo, Bing, Brave Search or Startpage.
- Blocks ads and trackers on its own, without an extension, with the filter lists uBlock Origin uses.
- Saves passwords and signs in with passkeys.
- Private windows that keep nothing after they close.
- Mouse gestures: hold the right button over a page and draw a line to go back or forward, open, close or reload a tab.
- A status bar under the page, as in the browsers of old: where a link leads, how a page loads, and the zoom.
- Syncs bookmarks, passwords, history and open tabs between your computers through a burakov account, encrypted on your
  computer before they leave it. The browser works without an account, too.

<p align="center">
  <img src="docs/screenshots/groups-light.jpg" width="900" alt="Tabs in two groups in the light theme, one group open and one folded">
</p>

## What it leaves out

Extensions, reader mode, developer tools and Linux. PDF files are downloaded, not shown.

## Your data

- Anticenter has no telemetry and no crash reports. Today it goes online for one thing: once a day, with "Update
  automatically" on in Settings, and when you press "Check now", it asks GitHub for a newer version.
- A newer version is installed only after the download was checked against the signing key of Anticenter. It takes the
  place of the running one the next time the browser starts, or at once with "Restart now". A copy from Scoop, Homebrew
  or winget, or a portable one, only says that a version is out.
- The prototype keeps where its windows stood and its log in your user data folder:
  `%APPDATA%\burakov\anticenter\data` on Windows, `~/Library/Application Support/net.burakov.anticenter` on macOS.
  `anticenter.log` says what went wrong. It has no addresses of the pages you open and is rotated at 1 MB.

<p align="center">
  <img src="docs/screenshots/settings-dark.jpg" width="900" alt="The settings in the dark theme, at the start pages and the languages of sites">
</p>

## Install

Each release on the [Releases page](https://github.com/Nickbur/anticenter/releases) has:

- `anticenter-win-x64.exe`, an installer for Windows 10 and 11 that puts Anticenter into
  `%LOCALAPPDATA%\Programs\Anticenter` for your account, without administrator rights. The uninstaller takes it away,
  and your data only if you tick that.
- `anticenter-win-x64-portable.zip`, the same files without an installer.
- `anticenter-mac-arm64.dmg` for Apple Silicon and `anticenter-mac-x64.dmg` for Intel Macs, signed and notarized.
- `SHA256SUMS.txt` with the checksum of every file.

Package managers get each release too:

```bash
winget install burakov.anticenter
scoop bucket add burakov https://github.com/Nickbur/scoop-bucket && scoop install anticenter
brew install --cask nickbur/tap/anticenter
```

There is no release yet: the commands under [Development](#development) run the prototype.

Windows may show "Windows protected your PC" for an installer that isn't signed: click "More info", then "Run anyway". The
checksum tells you that the file is the one published here.

## Development

Anticenter is a native Rust application on [GPUI Kit](https://crates.io/crates/gpui-kit) 0.13. It needs Rust 1.100 or
newer; [BUILD.md](BUILD.md) has the toolchain, the tests and the packaging.

```bash
git clone https://github.com/Nickbur/anticenter.git
cd anticenter
cargo run
```

A debug build is a separate app, anticenter-dev, with its own data folder and the example data, so it never touches an
installed Anticenter. `cargo run -- --scenario typing` opens the window in a state that is hard to reach by hand; BUILD.md
lists them all.

Issues and pull requests are welcome; [CONTRIBUTING.md](CONTRIBUTING.md) says how, and [SECURITY.md](SECURITY.md) how to
report a security issue. Before you send a change, run `npm install` once and then `npm run build`: it checks the
formatting, the wording, Clippy's warnings, the licenses of the dependencies and the coverage of the tests, and builds a
release binary.

## Code signing policy

Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by
[SignPath Foundation](https://signpath.org).

- Committers and reviewers: [Mykola Burakov](https://github.com/Nickbur)
- Approvers: [Mykola Burakov](https://github.com/Nickbur)

SignPath signs the Windows program `anticenter.exe` and its installer `anticenter-win-x64.exe`, built from the source
code of this repository by [`release.yml`](.github/workflows/release.yml) on GitHub's servers. I approve each signing
request by hand. A release signed this way says so on its release page.

Privacy: Anticenter has no telemetry. What it sends over the network, and when, is listed under [Your data](#your-data).

## License

Anticenter is dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. The licenses of
the Rust crates compiled into it are in [`THIRD-PARTY-NOTICES`](THIRD-PARTY-NOTICES), which every package carries.

<p align="center">
  <sub>Made by <a href="https://burakov.net">burakov</a> / <a href="https://github.com/Nickbur/anticenter/issues">Issues</a></sub>
</p>
