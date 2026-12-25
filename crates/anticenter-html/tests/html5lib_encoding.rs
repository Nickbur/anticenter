//! The judge of encoding sniffing (spec 8): every case of the encoding suite
//! of html5lib-tests, which `scripts/suites.mjs` fetches into `suites/`.
//!
//! A case gives the bytes of a document and the encoding it ends up with,
//! when nothing outside the bytes names one and windows-1252 is the default:
//! a byte order mark, a declaration the prescan finds, or a `<meta>` the
//! parser finds later and parses the document again for.
//! The cases of `LATER` need a part of the engine that comes at a later
//! stage (spec 3.1). They run too and must still fail: one that starts
//! passing has to leave the list.

use anticenter_encoding::Encoding;
use anticenter_gc::Heap;
use anticenter_html::parse_document_bytes;
use std::path::{Path, PathBuf};

/// A file, the number of a case in it, and what the case needs.
const LATER: [(&str, usize, &str); 1] =
    [("scripted/tests1.dat", 0, "document.write (stages 5 and 6)")];

fn suite() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../suites/html5lib-tests/encoding")
}

/// The cases of a `.dat` file: the bytes after `#data` and the label after
/// `#encoding`. The line break that ends the data is the file's, not the
/// case's.
fn cases(file: &Path) -> Vec<(Vec<u8>, String)> {
    let text = std::fs::read(file).unwrap();
    let marker = b"#data\n";
    let mut starts: Vec<usize> = (0..text.len())
        .filter(|&at| text[at..].starts_with(marker) && (at == 0 || text[at - 1] == b'\n'))
        .map(|at| at + marker.len())
        .collect();
    starts.push(text.len() + marker.len());
    starts
        .windows(2)
        .map(|pair| {
            let case = &text[pair[0]..pair[1] - marker.len()];
            let split = case
                .windows(11)
                .position(|window| window == b"\n#encoding\n")
                .expect("a case names its encoding");
            let label = case[split + 11..]
                .split(|&byte| byte == b'\n')
                .next()
                .unwrap();
            (
                case[..split].to_vec(),
                String::from_utf8(label.to_vec()).unwrap(),
            )
        })
        .collect()
}

#[test]
fn every_case_of_the_html5lib_encoding_suite_passes() {
    let folder = suite();
    assert!(
        folder.is_dir(),
        "{} is missing: run `node scripts/suites.mjs`",
        folder.display()
    );
    let (mut runs, mut later, mut failures) = (0, Vec::new(), Vec::new());
    for name in [
        "tests1.dat",
        "tests2.dat",
        "test-yahoo-jp.dat",
        "scripted/tests1.dat",
    ] {
        for (number, (data, label)) in cases(&folder.join(name)).into_iter().enumerate() {
            runs += 1;
            let want =
                Encoding::for_label(label.as_bytes()).expect("the suite names known encodings");
            let mut heap = Heap::new();
            let document = parse_document_bytes(&mut heap, &data, false, Encoding::Windows1252);
            let got = heap.get(document).encoding();
            let pinned = LATER
                .iter()
                .find(|(file, at, _)| *file == name && *at == number);
            match pinned {
                Some((.., needs)) if got == want => {
                    failures.push(format!(
                        "{name} #{number} passes now, though LATER says it needs {needs}"
                    ));
                }
                Some(_) => later.push((name, number)),
                None if got != want => failures.push(format!(
                    "{name} #{number}: want {}, got {}\n{}",
                    want.name(),
                    got.name(),
                    String::from_utf8_lossy(&data[..data.len().min(200)])
                )),
                None => {}
            }
        }
    }
    assert!(runs > 80, "only {runs} runs");
    for (file, at, _) in LATER {
        assert!(
            later.contains(&(file, at)),
            "{file} #{at} of LATER is not in the suite"
        );
    }
    assert!(
        failures.is_empty(),
        "{} of {runs} runs failed:\n\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}
