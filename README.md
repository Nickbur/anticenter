# Anticenter

A web browser with its own engine, for Windows and macOS.

Most browsers draw pages with an engine from Google, Apple or Mozilla. Anticenter's engine is written here: the HTML and
CSS parsing, the layout, the painting and the JavaScript are part of this project. Later the same engine becomes the web
engine of OMOS, an operating system I'm building.

**Where it stands:** a prototype of the window on example data. The engine isn't written yet, so it can't open real sites.

## What I'm building

- Tabs in a column on the left, the page beside them as a sheet of its own.
- A search engine you choose yourself at the first start: Google, DuckDuckGo, Bing, Brave Search or Startpage.
- Blocks ads and trackers on its own, without an extension.
- Saves passwords and signs in with passkeys.
- Private windows that keep nothing after they close.
- Mouse gestures: hold the right button over a page and draw a line to go back or forward, open, close or reload a tab.
- Syncs bookmarks, passwords, history and open tabs between your computers through a burakov account, encrypted on your
  computer before they leave it. The browser works without an account, too.

What it leaves out: extensions, reader mode, developer tools and Linux. PDF files are downloaded, not shown.

## Running it

Rust (stable) and Node.js 24.16 or newer:

```sh
npm install
npm run serve
```

`npm run build` runs every check: formatting, wording, Clippy, licenses, tests with coverage and a release build.
[CONTRIBUTING.md](CONTRIBUTING.md) says how to send a change.

## License

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. The licenses of the crates inside are in
[THIRD-PARTY-NOTICES](THIRD-PARTY-NOTICES).
