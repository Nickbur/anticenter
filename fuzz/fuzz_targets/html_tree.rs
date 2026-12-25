//! Fuzz target: HTML tree construction (`anticenter_html::parse_document`,
//! `parse_document_bytes`, `parse_fragment`).
//!
//! The first byte picks scripting (its low bit) and what the rest is: the
//! code units of a fragment in one of the elements whose context changes how
//! it parses, the bytes of a whole document, which may declare its encoding,
//! or the code units of a whole document, two bytes to a unit. Invariants:
//! every link of the tree agrees with its counterpart (a parent and its
//! children, a node and its siblings), template contents included; a document
//! holds one element, its root; a document from bytes is never in
//! x-user-defined, and is in UTF-16 only when its first bytes say so.

#![no_main]

use anticenter_dom::{Namespace, Node, NodeKind, QuirksMode};
use anticenter_encoding::Encoding;
use anticenter_gc::{Gc, Heap};
use anticenter_html::{parse_document, parse_document_bytes, parse_fragment, sniff_encoding};
use libfuzzer_sys::fuzz_target;

const CONTEXTS: [(Namespace, &str); 15] = [
    (Namespace::Html, "body"),
    (Namespace::Html, "html"),
    (Namespace::Html, "table"),
    (Namespace::Html, "tbody"),
    (Namespace::Html, "tr"),
    (Namespace::Html, "td"),
    (Namespace::Html, "select"),
    (Namespace::Html, "template"),
    (Namespace::Html, "textarea"),
    (Namespace::Html, "script"),
    (Namespace::Html, "plaintext"),
    (Namespace::Html, "frameset"),
    (Namespace::Svg, "foreignObject"),
    (Namespace::Svg, "path"),
    (Namespace::MathMl, "annotation-xml"),
];

/// Checks the links of every node under `root`, without recursion: the input
/// may nest elements as deep as it likes.
fn check(heap: &Heap, root: Gc<Node>) {
    let mut pending = vec![root];
    while let Some(parent) = pending.pop() {
        let node = heap.get(parent);
        let mut previous = None;
        let mut child = node.first_child();
        while let Some(at) = child {
            let current = heap.get(at);
            assert_eq!(current.parent(), Some(parent));
            assert_eq!(current.previous_sibling(), previous);
            pending.push(at);
            previous = Some(at);
            child = current.next_sibling();
        }
        assert_eq!(node.last_child(), previous);
        if let Some(contents) = node
            .as_element()
            .and_then(|element| element.template_contents)
        {
            assert_eq!(heap.get(contents).parent(), None);
            pending.push(contents);
        }
    }
}

/// Checks the children of a document: one element, the `html` root.
fn check_document(heap: &Heap, document: Gc<Node>) {
    check(heap, document);
    let mut elements = 0;
    let mut child = heap.get(document).first_child();
    while let Some(at) = child {
        if let NodeKind::Element(element) = &heap.get(at).kind {
            assert!(element.is(Namespace::Html, "html"));
            elements += 1;
        }
        child = heap.get(at).next_sibling();
    }
    assert_eq!(elements, 1);
}

fuzz_target!(|data: &[u8]| {
    let Some((&first, rest)) = data.split_first() else {
        return;
    };
    let scripting = first & 1 == 1;
    let mut heap = Heap::new();
    let pick = usize::from(first >> 1);
    if (CONTEXTS.len()..CONTEXTS.len() * 2).contains(&pick) {
        let document = parse_document_bytes(&mut heap, rest, scripting, Encoding::Windows1252);
        check_document(&heap, document);
        let encoding = heap.get(document).encoding();
        assert_ne!(encoding, Encoding::XUserDefined);
        if matches!(encoding, Encoding::Utf16Be | Encoding::Utf16Le) {
            assert_eq!(sniff_encoding(rest, Encoding::Windows1252).0, encoding);
        }
        return;
    }
    let units: Vec<u16> = rest
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&pair| u16::from_le_bytes(pair))
        .collect();
    if pick < CONTEXTS.len() {
        let (namespace, name) = CONTEXTS[pick];
        let context = Node::element(&mut heap, namespace, name.into(), Vec::new());
        let fragment = parse_fragment(&mut heap, context, &units, scripting, QuirksMode::NoQuirks);
        assert_eq!(
            heap.get(context).first_child(),
            None,
            "the context stays as it was"
        );
        check(&heap, fragment);
    } else {
        let document = parse_document(&mut heap, &units, scripting);
        check_document(&heap, document);
    }
});
