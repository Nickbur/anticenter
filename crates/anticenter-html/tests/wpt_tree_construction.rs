//! The judge of tree construction (spec 8): every case of the `.dat` files of
//! web-platform-tests' `html/syntax/parsing/resources`, which held
//! html5lib-tests' tree-construction suite until it moved there in June 2026.
//! `scripts/suites.mjs` fetches them into `suites/`.
//!
//! A case passes when the tree the parser builds, written the way the suite
//! writes it, is the tree it expects. The files also list parse errors, in
//! the old codes of html5lib rather than the standard's, so they are not
//! compared.
//!
//! The cases of `LATER` need a part of the engine that comes at a later
//! stage (spec 3.1). They run too and must still fail: one that starts
//! passing has to leave the list.

use anticenter_dom::tree::children;
use anticenter_dom::{Namespace, Node, NodeKind, QuirksMode};
use anticenter_gc::{Gc, Heap};
use anticenter_html::{parse_document, parse_fragment};
use std::path::PathBuf;

/// A file, the number of a case in it, and what the case needs.
const LATER: [(&str, usize, &str); 10] = [
    (
        "scripted_adoption01.dat",
        0,
        "scripts run while parsing (stages 5 and 6)",
    ),
    (
        "scripted_ark.dat",
        0,
        "scripts run while parsing (stages 5 and 6)",
    ),
    (
        "scripted_foster01.dat",
        0,
        "scripts run while parsing (stages 5 and 6)",
    ),
    (
        "scripted_foster01.dat",
        1,
        "scripts run while parsing (stages 5 and 6)",
    ),
    (
        "scripted_webkit01.dat",
        0,
        "document.write (stages 5 and 6)",
    ),
    (
        "scripted_webkit01.dat",
        1,
        "document.write (stages 5 and 6)",
    ),
    (
        "webkit02.dat",
        44,
        "selectedcontent copies the selected option (forms, stage 6)",
    ),
    (
        "webkit02.dat",
        45,
        "selectedcontent copies the selected option (forms, stage 6)",
    ),
    (
        "webkit02.dat",
        46,
        "selectedcontent copies the selected option (forms, stage 6)",
    ),
    (
        "webkit02.dat",
        47,
        "selectedcontent copies the selected option (forms, stage 6)",
    ),
];

struct Case {
    data: String,
    /// The context element of a fragment case: `td`, `svg path`.
    fragment: Option<String>,
    /// `None` runs the case with scripting both on and off.
    scripting: Option<bool>,
    document: String,
}

fn suite() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../suites/wpt/html/syntax/parsing/resources")
}

/// The cases of a `.dat` file: sections that each start with a `#` line,
/// cases that end at a blank line before the next `#data`.
fn cases(text: &str) -> Vec<Case> {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out = Vec::new();
    let mut at = 0;
    while at < lines.len() {
        if lines[at] != "#data" {
            at += 1;
            continue;
        }
        at += 1;
        let mut data = Vec::new();
        while lines[at] != "#errors" {
            data.push(lines[at]);
            at += 1;
        }
        let (mut fragment, mut scripting, mut document) = (None, None, Vec::new());
        while at < lines.len() {
            match lines[at] {
                "#document-fragment" => {
                    fragment = Some(lines[at + 1].to_string());
                    at += 2;
                }
                "#script-off" => {
                    scripting = Some(false);
                    at += 1;
                }
                "#script-on" => {
                    scripting = Some(true);
                    at += 1;
                }
                "#document" => {
                    // A blank line ends the case when the next one starts
                    // after it; a text node may hold blank lines itself.
                    at += 1;
                    while at < lines.len()
                        && !(lines[at].is_empty()
                            && lines
                                .get(at + 1)
                                .is_none_or(|next| *next == "#data" || *next == "#description"))
                    {
                        document.push(lines[at]);
                        at += 1;
                    }
                    while document.last() == Some(&"") {
                        document.pop();
                    }
                    break;
                }
                _ => {
                    // #errors, #new-errors, #description and their lines.
                    at += 1;
                    while at < lines.len() && !lines[at].starts_with('#') {
                        at += 1;
                    }
                }
            }
        }
        out.push(Case {
            data: data.join("\n"),
            fragment,
            scripting,
            document: document.join("\n"),
        });
    }
    out
}

fn prefix(namespace: Namespace) -> &'static str {
    match namespace {
        Namespace::Html => "html",
        Namespace::Svg => "svg",
        Namespace::MathMl => "math",
        Namespace::XLink => "xlink",
        Namespace::Xml => "xml",
        Namespace::XmlNs => "xmlns",
    }
}

/// The children of `node` written as the suite writes a tree.
fn dump(heap: &Heap, node: Gc<Node>, depth: usize, out: &mut Vec<String>) {
    let indent = |depth: usize| format!("| {}", "  ".repeat(depth));
    for child in children(heap, node) {
        let line = match &heap.get(child).kind {
            NodeKind::Element(element) => {
                let name = element.local_name.to_string_lossy();
                let tag = match element.namespace {
                    Namespace::Html => format!("<{name}>"),
                    namespace => format!("<{} {name}>", prefix(namespace)),
                };
                out.push(format!("{}{tag}", indent(depth)));
                let mut attributes: Vec<String> = element
                    .attributes
                    .iter()
                    .map(|attribute| {
                        let local = attribute.local_name.to_string_lossy();
                        let name = match attribute.namespace {
                            Some(namespace) => format!("{} {local}", prefix(namespace)),
                            None => local,
                        };
                        format!("{name}=\"{}\"", attribute.value.to_string_lossy())
                    })
                    .collect();
                attributes.sort();
                for attribute in attributes {
                    out.push(format!("{}{attribute}", indent(depth + 1)));
                }
                if let Some(contents) = element.template_contents {
                    out.push(format!("{}content", indent(depth + 1)));
                    dump(heap, contents, depth + 2, out);
                }
                dump(heap, child, depth + 1, out);
                continue;
            }
            NodeKind::Text(data) => format!("\"{}\"", data.to_string_lossy()),
            NodeKind::Comment(data) => format!("<!-- {} -->", data.to_string_lossy()),
            NodeKind::ProcessingInstruction { target, data } => {
                format!(
                    "<?{} {}?>",
                    target.to_string_lossy(),
                    data.to_string_lossy()
                )
            }
            NodeKind::DocumentType(doctype) => {
                let (public, system) = (
                    doctype.public_id.to_string_lossy(),
                    doctype.system_id.to_string_lossy(),
                );
                if public.is_empty() && system.is_empty() {
                    format!("<!DOCTYPE {}>", doctype.name.to_string_lossy())
                } else {
                    format!(
                        "<!DOCTYPE {} \"{public}\" \"{system}\">",
                        doctype.name.to_string_lossy()
                    )
                }
            }
            NodeKind::Document { .. } | NodeKind::DocumentFragment => unreachable!("not a child"),
        };
        out.push(format!("{}{line}", indent(depth)));
    }
}

/// The tree the parser builds for `case`.
fn build(case: &Case, scripting: bool) -> String {
    let mut heap = Heap::new();
    let input: Vec<u16> = case.data.encode_utf16().collect();
    let root = match &case.fragment {
        None => parse_document(&mut heap, &input, scripting),
        Some(context) => {
            let (namespace, name) = match context.split_once(' ') {
                Some(("svg", name)) => (Namespace::Svg, name),
                Some(("math", name)) => (Namespace::MathMl, name),
                _ => (Namespace::Html, context.as_str()),
            };
            let element = Node::element(&mut heap, namespace, name.into(), Vec::new());
            parse_fragment(&mut heap, element, &input, scripting, QuirksMode::NoQuirks)
        }
    };
    let mut lines = Vec::new();
    dump(&heap, root, 0, &mut lines);
    lines.join("\n")
}

#[test]
fn every_tree_construction_case_of_web_platform_tests_passes() {
    let folder = suite();
    assert!(
        folder.is_dir(),
        "{} is missing: run `node scripts/suites.mjs`",
        folder.display()
    );
    let mut files: Vec<PathBuf> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "dat"))
        .collect();
    files.sort();
    let (mut runs, mut names, mut failures, mut later) = (0, Vec::new(), Vec::new(), Vec::new());
    for file in &files {
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        for (number, case) in cases(&std::fs::read_to_string(file).unwrap())
            .iter()
            .enumerate()
        {
            let modes = match case.scripting {
                Some(scripting) => vec![scripting],
                None => vec![false, true],
            };
            let pinned = LATER
                .iter()
                .find(|(file, at, _)| *file == name && *at == number);
            for scripting in modes {
                runs += 1;
                let got = build(case, scripting);
                let title = format!(
                    "{name} #{number} (scripting {scripting}, fragment {:?})",
                    case.fragment
                );
                match pinned {
                    Some((.., needs)) if got == case.document => {
                        names.push(format!(
                            "{title} passes now, though LATER says it needs {needs}"
                        ));
                    }
                    Some(_) => later.push((name.clone(), number)),
                    None if got != case.document => {
                        failures.push(format!(
                            "{title}:\n{}\n-- want\n{}\n-- got\n{got}",
                            case.data, case.document
                        ));
                        names.push(title);
                    }
                    None => {}
                }
            }
        }
    }
    assert!(runs > 3000, "only {runs} runs");
    for (file, at, _) in LATER {
        assert!(
            later
                .iter()
                .any(|(seen, number)| seen == file && *number == at),
            "{file} #{at} of LATER is not in the suite"
        );
    }
    assert!(
        names.is_empty(),
        "{} of {runs} runs failed:\n{}\n\n{}",
        failures.len(),
        names.join("\n"),
        failures
            .iter()
            .take(12)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n\n")
    );
}
