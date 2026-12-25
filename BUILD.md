# Building Anticenter

Rust 1.100 or newer, with the MSVC tools on Windows (Visual Studio Build Tools) or Xcode's command line tools on macOS.
The first build compiles about 870 crates.

The repository is a Cargo workspace: the window is the root crate, the engine is the crates under `crates/`, which OMOS
takes as well. The engine crates are `no_std` with `alloc` and build for the three architectures of OMOS, so the check
needs their targets, added once:

```bash
rustup target add x86_64-unknown-none aarch64-unknown-none riscv64gc-unknown-none-elf
```

| Crate | What it is |
| --- | --- |
| `anticenter-gc` | the garbage collector: one heap for the DOM and JavaScript, typed handles, precise roots |
| `anticenter-string` | the string the DOM and JavaScript share: UTF-16 code units, one byte each where they fit |
| `anticenter-dom` | the document tree, whose nodes live in that heap |
| `anticenter-encoding` | the encodings of the Encoding Standard: their names, labels, byte order marks and decoders |
| `anticenter-html` | the HTML parser: from a document's bytes, with the encoding they declare, to its tree |

## Run

```bash
cargo run
```

Debug builds are a separate app, anticenter-dev, with a data folder of its own: `%APPDATA%\burakov\anticenter-dev` on
Windows, `~/Library/Application Support/net.burakov.anticenter-dev` on macOS. They never touch an installed copy. They
start with example data: tabs, history, bookmarks, passwords and downloads of made-up sites, so every part of the window
has something to show. Release builds start empty. `RUST_LOG=info` shows the log in the terminal.

## Debug scenarios

A debug build can open the window in a state that is hard to reach by hand:

```bash
cargo run -- --scenario typing
cargo run -- --scenario settings-about --theme light
```

A wrong name lists them all.

| Scenarios | What they show |
| --- | --- |
| `edge-tabs`, `two-tabs`, `names-site-info`, `names-history`, `names-passwords`, `names-bookmarks`, `history-5000`, `history-5000-search` | names far longer than their rows, few tabs, a history of thousands |
| `browsing`, `new-tab`, `typing`, `suggestions`, `loading`, `long-titles`, `many-tabs`, `fresh`, `zoom`, `wide-column`, `folded-column`, `sound`, `gesture`, `report`, `close-window` | the window, the address field and the tab column |
| `groups`, `groups-folded-column`, `tab-menu`, `group-editor` | groups of tabs |
| `no-picture`, `not-found`, `offline`, `not-encrypted`, `certificate`, `dangerous`, `asks` | pages that don't come, or come with a warning |
| `site-info`, `site-info-unsafe`, `blocking`, `blocking-off`, `blocking-none`, `downloads-popover`, `downloads-empty`, `closed-tabs`, `closed-tabs-empty`, `page-size`, `link`, `menu`, `star`, `find`, `find-none` | what opens over the page |
| `history`, `history-search`, `history-nothing-found`, `history-clear`, `history-empty`, `downloads`, `downloads-page-empty`, `passwords`, `passwords-shown`, `passwords-edit`, `passwords-delete`, `passwords-search`, `passwords-empty` | the browser's own pages |
| `settings`, `settings-search`, `settings-blocking`, `settings-tabs`, `settings-start-pages`, `settings-privacy`, `settings-privacy-dialog`, `settings-sites`, `settings-site`, `confirm-password`, `settings-import`, `settings-importing`, `settings-imported`, `settings-appearance`, `settings-passwords`, `settings-downloads`, `settings-found` | the settings |
| `settings-sync`, `sync-email`, `sync-code`, `sync-code-wrong`, `sync-passphrase`, `sync-recovery`, `sync-unlock`, `settings-synced`, `settings-sync-failed` | signing in to sync |
| `settings-about`, `update-found`, `update-loading`, `update-ready`, `update-failed` | About and the updates |
| `bookmarks`, `bookmarks-search`, `bookmarks-empty-folder`, `bookmarks-edit`, `bookmarks-undo` | the window of the bookmarks |
| `private`, `two-windows`, `first-launch`, `first-launch-chosen`, `first-launch-import` | a private window, two windows, the first start |

## Commands

`package.json` is a list of commands for the editor's npm panel. They need Node.js 24.16 or newer and one
`npm install`, which also turns on the Git hooks.

```bash
npm run serve            # cargo run
npm run fix              # Prettier, cargo fmt, cargo clippy --fix
npm run build            # every check below, then the release binary
npm run license-check    # regenerate THIRD-PARTY-NOTICES
```

`npm run build` stops at the first failure:

1. Prettier, and `scripts/unslop-check.mjs`, the copy check
2. `cargo fmt --check`, `cargo clippy` over the workspace with warnings as errors
3. `cargo deny check licenses bans sources`: permissive licences only, plus MPL-2.0 for crates used unmodified; then the
   engine alone against `crates/deny.toml`, the licence list of OMOS, which has no MPL-2.0
4. The engine crates built for `x86_64-unknown-none`, `aarch64-unknown-none` and `riscv64gc-unknown-none-elf`
5. `scripts/suites.mjs`: the test suites the engine is judged by, fetched into `suites/` at the commits of
   `suites/manifest.json`, only the folders the tests read. The first build needs the network; later ones skip a suite
   that is at its commit. A newer commit is a change of the manifest.
6. Vitest for the scripts, at 80% coverage for each file
7. `cargo llvm-cov` over the workspace: 80% of all lines and regions, 90% for the browser's data under `src/model/` and
   for the engine under `crates/` (`scripts/coverage-check.mjs`)
8. `scripts/fuzz.mjs`: the fuzz targets of `fuzz/`, 25 seconds each, half the processors at once, after `cargo fmt` and
   `cargo clippy` of their workspace. Skipped with a warning on Windows, where libFuzzer does not build reliably with
   MSVC; the engine is the same code everywhere, and CI fuzzes it on macOS
9. `cargo build --release`

It needs these cargo tools, installed once (cargo-fuzz not on Windows):

```bash
cargo install cargo-deny --locked
cargo install cargo-about --locked --features cli
cargo install cargo-llvm-cov --locked
cargo install cargo-fuzz --locked
```

## Tests

`cargo test` runs everything. Not with `--release`: the window tests find buttons by their names, which GPUI records in
debug builds only. Those tests (`src/ui/window_tests/`) open the real window off screen, at one and two pixels to a
point, press its keys and buttons where they are drawn, and look at what it shows. The updates are asked of a test
server on the computer itself, with a key made for the tests.

The engine is judged by the suites in `suites/` (`node scripts/suites.mjs` fetches them); `cargo test -p anticenter-html`
runs the three judges of the parser in `crates/anticenter-html/tests/`:

- `html5lib_tokenizer.rs`: every case of html5lib-tests' tokenizer suite, twice, the input at once and one code unit at
  a time, comparing the tokens and the codes of the parse errors.
- `wpt_tree_construction.rs`: every case of the `.dat` files of web-platform-tests' `html/syntax/parsing`, documents
  and fragments, with scripting on and off, comparing the tree.
- `html5lib_encoding.rs`: every case of html5lib-tests' encoding suite, comparing the encoding a document parsed from
  its bytes ends up with, a `<meta>` past the first 1024 bytes included.

A case that needs a later stage of the engine (scripts running while the page parses, the behaviour of form controls)
is listed in `LATER` of its judge with what it needs. It runs too and must still fail, so the list never keeps a case
that passes.

The parsers of outside data have fuzz targets in `fuzz/`, a workspace of its own for
[cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz). Without a sanitizer it builds on stable Rust: the parsers are safe
Rust, so a sanitizer would find nothing more. Each target states the invariants it checks. A build starts each from the
seeds of `fuzz/seeds/` and the corpus it kept in `target/fuzz/corpus/`, so every build goes deeper; what crashes a target
lands in `target/fuzz/artifacts/` and becomes a test of its crate. One target for longer:

```bash
cargo fuzz run --sanitizer none --debug-assertions html_tree target/fuzz/corpus/html_tree fuzz/seeds/html_tree -- -max_total_time=600
```

## Packages and releases

`cargo build --release` is enough to use Anticenter yourself. What people download is made with
[cargo-packager](https://github.com/crabnebula-dev/cargo-packager) 0.11.8, set up in `[package.metadata.packager]` of
`Cargo.toml`. It only wraps the program that is already built, so it never replaces one that was signed:

```bash
cargo install cargo-packager --version 0.11.8 --locked
cargo build --release
cargo packager --release --formats nsis                                           # Windows
cargo packager --release --target aarch64-apple-darwin --formats app,dmg          # macOS
```

The packages land in `target/packages`.

- **Windows:** an installer for the user, made from `packaging/windows/installer.nsi` (the template of cargo-packager with
  a few changes, each marked `Anticenter:`). It installs into `%LOCALAPPDATA%\Programs\Anticenter` without administrator
  rights. An update runs it in passive mode as the browser quits, and it waits for the browser to end before it copies
  anything; a person who runs it with the browser open is asked to close it. The uninstaller asks about your data. An
  old version that an update replaces leaves it as it is. The C++ runtime is inside the program (`.cargo/config.toml`),
  so nothing else has to be installed. A new version of cargo-packager means comparing its template with this one.
- **macOS:** `Anticenter.app` and a `.dmg`, signed with a Developer ID certificate and notarized. It needs
  `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_API_KEY`, `APPLE_API_ISSUER` and `APPLE_API_KEY_PATH`.
  cargo-packager notarizes the app and only signs the `.dmg`; the release workflow notarizes that as well.

### A release

1. Set the version in `Cargo.toml` and `package.json`, commit, and push a tag `vX.Y.Z` with the same number.
2. `release.yml` builds the Windows installer, a portable ZIP, a disk image for Apple Silicon and one for Intel, and signs
   the updates. `scripts/release.mjs` adds `latest.json`, which the browser asks for, and `SHA256SUMS.txt`. All of it
   goes into a draft of a GitHub release, under the list of changes GitHub makes from the commits.
3. Publishing the draft starts `packages.yml`, which puts the version into Scoop, Homebrew and winget.

An update is installed only when it was signed with the key whose public half is in `src/update.rs`. A downloaded and
checked version takes the place of the running one when the browser quits, or at once with "Restart now". Windows
signing goes through [SignPath](https://signpath.org); without its token the Windows installer is released unsigned. The
secrets are in the `release` environment of the repository. `ci.yml` runs `npm run build` on Windows and macOS for every
push and pull request.

`gpui-fast` is held at 0.1.22 in `Cargo.lock`: GPUI Kit 0.13 asks for a feature that later versions don't have.
`cargo update` breaks the build until the kit is updated.
