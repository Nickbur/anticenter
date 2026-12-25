//! The tree as the HTML parser builds it, and how long its nodes live.

use crate::tree::{append, children, insert, move_children, remove};
use crate::{Attribute, DocumentType, Namespace, Node, NodeKind, QuirksMode};
use anticenter_encoding::Encoding;
use anticenter_gc::{Gc, Heap};
use anticenter_string::Str;

fn html(heap: &mut Heap, name: &str) -> Gc<Node> {
    Node::element(heap, Namespace::Html, name.into(), Vec::new())
}

/// What a node is called in these tests: an element's name, a text's data.
fn label(heap: &Heap, node: Gc<Node>) -> String {
    match &heap.get(node).kind {
        NodeKind::Element(element) => element.local_name.to_string_lossy(),
        NodeKind::Text(data) => format!("\"{}\"", data.to_string_lossy()),
        NodeKind::Comment(data) => format!("<!--{}-->", data.to_string_lossy()),
        NodeKind::DocumentType(doctype) => {
            format!("<!DOCTYPE {}>", doctype.name.to_string_lossy())
        }
        NodeKind::Document { .. } => "#document".into(),
        NodeKind::DocumentFragment => "#fragment".into(),
        NodeKind::ProcessingInstruction { target, data } => {
            format!(
                "<?{} {}?>",
                target.to_string_lossy(),
                data.to_string_lossy()
            )
        }
    }
}

/// The children of `parent` by label, after checking that every link agrees
/// with the others: parent, first and last child, both siblings.
fn kids(heap: &Heap, parent: Gc<Node>) -> Vec<String> {
    let list: Vec<Gc<Node>> = children(heap, parent).collect();
    let node = heap.get(parent);
    assert_eq!(node.first_child(), list.first().copied());
    assert_eq!(node.last_child(), list.last().copied());
    for (at, &child) in list.iter().enumerate() {
        let child_node = heap.get(child);
        assert_eq!(child_node.parent(), Some(parent));
        let before = at.checked_sub(1).map(|at| list[at]);
        assert_eq!(child_node.previous_sibling(), before);
        assert_eq!(child_node.next_sibling(), list.get(at + 1).copied());
    }
    list.iter().map(|&child| label(heap, child)).collect()
}

#[test]
fn a_document_grows_by_appending() {
    let mut heap = Heap::new();
    let document = Node::document(&mut heap);
    let doctype = Node::doctype(
        &mut heap,
        DocumentType {
            name: "html".into(),
            public_id: "".into(),
            system_id: "".into(),
        },
    );
    let root = html(&mut heap, "html");
    let head = html(&mut heap, "head");
    let body = html(&mut heap, "body");
    append(&mut heap, document, doctype);
    append(&mut heap, document, root);
    append(&mut heap, root, head);
    append(&mut heap, root, body);
    let comment = Node::comment(&mut heap, " after ".into());
    append(&mut heap, document, comment);
    let instruction = Node::processing_instruction(&mut heap, "app".into(), "mode=dark".into());
    append(&mut heap, document, instruction);
    assert_eq!(
        kids(&heap, document),
        [
            "<!DOCTYPE html>",
            "html",
            "<!-- after -->",
            "<?app mode=dark?>"
        ]
    );
    assert_eq!(kids(&heap, root), ["head", "body"]);
    assert!(kids(&heap, body).is_empty());
}

#[test]
fn a_node_goes_in_before_the_first_a_middle_or_no_child() {
    let mut heap = Heap::new();
    let table = html(&mut heap, "table");
    let [a, b, c, d] = ["a", "b", "c", "d"].map(|name| html(&mut heap, name));
    insert(&mut heap, table, c, None);
    insert(&mut heap, table, a, Some(c));
    insert(&mut heap, table, b, Some(c));
    insert(&mut heap, table, d, None);
    assert_eq!(kids(&heap, table), ["a", "b", "c", "d"]);
}

#[test]
#[should_panic(expected = "is not a child of")]
fn inserting_before_a_node_of_another_parent_panics() {
    let mut heap = Heap::new();
    let (one, two) = (html(&mut heap, "ul"), html(&mut heap, "ol"));
    let item = html(&mut heap, "li");
    append(&mut heap, two, item);
    let other = html(&mut heap, "li");
    insert(&mut heap, one, other, Some(item));
}

#[test]
fn a_node_with_a_parent_moves_out_of_it() {
    let mut heap = Heap::new();
    let (from, to) = (html(&mut heap, "p"), html(&mut heap, "div"));
    let b = html(&mut heap, "b");
    append(&mut heap, from, b);
    append(&mut heap, to, b);
    assert!(kids(&heap, from).is_empty());
    assert_eq!(kids(&heap, to), ["b"]);
}

#[test]
fn removing_the_first_a_middle_the_last_and_the_only_child_keeps_the_links() {
    let mut heap = Heap::new();
    let list = html(&mut heap, "ul");
    let items = ["1", "2", "3", "4"].map(|data| Node::text(&mut heap, data.into()));
    for item in items {
        append(&mut heap, list, item);
    }
    remove(&mut heap, items[1]);
    assert_eq!(kids(&heap, list), ["\"1\"", "\"3\"", "\"4\""]);
    remove(&mut heap, items[0]);
    remove(&mut heap, items[3]);
    assert_eq!(kids(&heap, list), ["\"3\""]);
    remove(&mut heap, items[2]);
    assert!(kids(&heap, list).is_empty());
    let alone = heap.get(items[2]);
    assert_eq!(
        (
            alone.parent(),
            alone.previous_sibling(),
            alone.next_sibling()
        ),
        (None, None, None)
    );
    remove(&mut heap, items[2]);
}

#[test]
fn the_children_move_to_another_node_in_order() {
    let mut heap = Heap::new();
    let (block, formatting) = (html(&mut heap, "div"), html(&mut heap, "b"));
    let kept = html(&mut heap, "i");
    append(&mut heap, formatting, kept);
    for name in ["p", "span"] {
        let child = html(&mut heap, name);
        append(&mut heap, block, child);
    }
    move_children(&mut heap, block, formatting);
    assert!(kids(&heap, block).is_empty());
    assert_eq!(kids(&heap, formatting), ["i", "p", "span"]);
}

#[test]
fn an_html_template_has_contents_apart_from_its_children() {
    let mut heap = Heap::new();
    let template = html(&mut heap, "template");
    let contents = heap.get(template).as_element().unwrap().template_contents;
    let contents = contents.expect("a template has contents");
    let cell = html(&mut heap, "td");
    append(&mut heap, contents, cell);
    assert!(kids(&heap, template).is_empty());
    assert_eq!(kids(&heap, contents), ["td"]);
    assert_eq!(label(&heap, contents), "#fragment");
    let svg = Node::element(&mut heap, Namespace::Svg, "template".into(), Vec::new());
    let div = html(&mut heap, "div");
    for other in [svg, div] {
        assert!(
            heap.get(other)
                .as_element()
                .unwrap()
                .template_contents
                .is_none()
        );
    }
}

#[test]
fn an_element_knows_its_name_and_attributes() {
    let mut heap = Heap::new();
    let mut href = Attribute::new("href".into(), "#a".into());
    href.namespace = Some(Namespace::XLink);
    href.prefix = Some("xlink".into());
    let class = Attribute::new("class".into(), "x".into());
    let link = Node::element(&mut heap, Namespace::Svg, "a".into(), vec![href, class]);
    let element = heap.get(link).as_element().unwrap();
    assert!(element.is(Namespace::Svg, "a"));
    assert!(!element.is(Namespace::Html, "a"));
    assert_eq!(element.attribute("class"), Some(&Str::from("x")));
    assert_eq!(element.attribute("href"), None, "that one is in xlink");
    heap.get_mut(link)
        .as_element_mut()
        .unwrap()
        .attributes
        .push(Attribute::new("id".into(), "top".into()));
    assert_eq!(
        heap.get(link).as_element().unwrap().attribute("id"),
        Some(&Str::from("top"))
    );
}

#[test]
fn only_elements_and_texts_answer_as_such() {
    let mut heap = Heap::new();
    let text = Node::text(&mut heap, "Lviv".into());
    let comment = Node::comment(&mut heap, "note".into());
    *heap.get_mut(text).as_text_mut().unwrap() = "Lviv at night".into();
    assert_eq!(label(&heap, text), "\"Lviv at night\"");
    assert!(heap.get(text).as_element().is_none());
    assert!(heap.get_mut(text).as_element_mut().is_none());
    assert!(heap.get_mut(comment).as_text_mut().is_none());
    assert_eq!(label(&heap, comment), "<!--note-->");
}

#[test]
fn a_document_starts_without_quirks() {
    let mut heap = Heap::new();
    let document = Node::document(&mut heap);
    assert_eq!(heap.get(document).quirks(), QuirksMode::NoQuirks);
    heap.get_mut(document).set_quirks(QuirksMode::LimitedQuirks);
    assert_eq!(heap.get(document).quirks(), QuirksMode::LimitedQuirks);
    assert_eq!(label(&heap, document), "#document");
}

#[test]
fn a_document_is_in_utf_8_until_its_bytes_say_otherwise() {
    let mut heap = Heap::new();
    let document = Node::document(&mut heap);
    assert_eq!(heap.get(document).encoding(), Encoding::Utf8);
    heap.get_mut(document).set_encoding(Encoding::Windows1251);
    assert_eq!(heap.get(document).encoding(), Encoding::Windows1251);
}

#[test]
#[should_panic(expected = "only a document has an encoding")]
fn an_element_has_no_encoding_to_read() {
    let mut heap = Heap::new();
    let body = html(&mut heap, "body");
    heap.get(body).encoding();
}

#[test]
#[should_panic(expected = "only a document has an encoding")]
fn an_element_has_no_encoding_to_set() {
    let mut heap = Heap::new();
    let body = html(&mut heap, "body");
    heap.get_mut(body).set_encoding(Encoding::Utf8);
}

#[test]
#[should_panic(expected = "only a document has a mode")]
fn an_element_has_no_mode_to_read() {
    let mut heap = Heap::new();
    let body = html(&mut heap, "body");
    heap.get(body).quirks();
}

#[test]
#[should_panic(expected = "only a document has a mode")]
fn an_element_has_no_mode_to_set() {
    let mut heap = Heap::new();
    let body = html(&mut heap, "body");
    heap.get_mut(body).set_quirks(QuirksMode::Quirks);
}

#[test]
fn a_rooted_document_keeps_its_tree_and_a_removed_branch_dies() {
    let mut heap = Heap::new();
    let document = Node::document(&mut heap);
    let root = heap.root(document);
    let body = html(&mut heap, "body");
    let template = html(&mut heap, "template");
    let contents = heap
        .get(template)
        .as_element()
        .unwrap()
        .template_contents
        .unwrap();
    let inside = html(&mut heap, "slot");
    append(&mut heap, contents, inside);
    let aside = html(&mut heap, "aside");
    let note = Node::text(&mut heap, "gone soon".into());
    append(&mut heap, document, body);
    append(&mut heap, body, template);
    append(&mut heap, body, aside);
    append(&mut heap, aside, note);
    assert_eq!(heap.collect(), 0, "everything hangs from the document");
    remove(&mut heap, aside);
    assert_eq!(heap.collect(), 2, "the aside and its text");
    assert!(!heap.is_alive(note));
    assert!(
        heap.is_alive(inside),
        "the contents of a template live with it"
    );
    assert_eq!(kids(&heap, root.get()), ["body"]);
}
