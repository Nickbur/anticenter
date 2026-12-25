//! Tree construction (HTML Standard, 13.2.6): the insertion modes that turn
//! tokens into a DOM, with the parts that repair broken markup: the list of
//! active formatting elements and its adoption agency, foster parenting out
//! of tables, and the rules for SVG and MathML inside HTML.
//!
//! Characters gather as pending text and become one text node at the next
//! token that is not a character, as the standard does it. The parser runs
//! between two safe points of the collector: its handles need no roots.

use crate::encoding::{Confidence, encoding_in_content, sniff_encoding};
use crate::tables::{
    FOREIGN_ATTRIBUTES, HTML_401_PREFIXES, LIMITED_QUIRKY_PREFIXES, QUIRKY_PUBLIC_IDS,
    QUIRKY_PUBLIC_PREFIXES, QUIRKY_SYSTEM_ID, SVG_ATTRIBUTES, SVG_TAGS,
};
use crate::tokenizer::{Doctype, State, Tag, Token, Tokenizer};
use alloc::string::String;
use alloc::vec::Vec;
use anticenter_dom::tree;
use anticenter_dom::{Attribute, DocumentType, Element, Namespace, Node, NodeKind, QuirksMode};
use anticenter_encoding::{Decoder, Encoding};
use anticenter_gc::{Gc, Heap};
use anticenter_string::Str;

const LF: u32 = 0x0A;
const REPLACEMENT: u32 = 0xFFFD;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Initial,
    BeforeHtml,
    BeforeHead,
    InHead,
    InHeadNoscript,
    AfterHead,
    InBody,
    Text,
    InTable,
    InTableText,
    InCaption,
    InColumnGroup,
    InTableBody,
    InRow,
    InCell,
    InTemplate,
    AfterBody,
    InFrameset,
    AfterFrameset,
    AfterAfterBody,
    AfterAfterFrameset,
}

/// An entry of the list of active formatting elements, with the token the
/// element was made from, so that it can be made again.
enum Entry {
    Marker,
    Element(Gc<Node>, Tag),
}

impl Entry {
    /// The token an element was made from; a marker has none.
    fn tag(&self) -> &Tag {
        match self {
            Entry::Element(_, tag) => tag,
            Entry::Marker => panic!("a marker has no tag"),
        }
    }
}

#[derive(Clone, Copy)]
enum Scope {
    Default,
    ListItem,
    Button,
    Table,
}

/// Where a node goes: the parent, and the child it goes before.
type Location = (Gc<Node>, Option<Gc<Node>>);

/// Parses a whole document from UTF-16 code units; `scripting` is whether
/// scripting is enabled for it, which decides how `<noscript>` parses.
pub fn parse_document(heap: &mut Heap, input: &[u16], scripting: bool) -> Gc<Node> {
    let document = Node::document(heap);
    let mut parser = Parser::new(heap, document, scripting);
    parser.run(input);
    document
}

/// Parses a whole document from its bytes (13.2.3): the encoding sniffing
/// algorithm chooses the encoding, `default` when nothing names one, and a
/// `<meta>` the parser finds later may start the parse again in the encoding
/// it declares. The document keeps the encoding its text was decoded with.
pub fn parse_document_bytes(
    heap: &mut Heap,
    bytes: &[u8],
    scripting: bool,
    default: Encoding,
) -> Gc<Node> {
    let (mut encoding, mut confidence) = sniff_encoding(bytes, default);
    loop {
        let mut decoder = Decoder::new(encoding);
        let mut input = Vec::new();
        decoder.decode(bytes, true, &mut input);
        let document = Node::document(heap);
        heap.get_mut(document).set_encoding(decoder.encoding());
        let mut parser = Parser::new(heap, document, scripting);
        parser.encoding = Some((decoder.encoding(), confidence));
        parser.run(&input);
        let Some(declared) = parser.restart else {
            return document;
        };
        (encoding, confidence) = (declared, Confidence::Certain);
    }
}

/// Parses `input` as the children of `context`, which stays as it is, into
/// a new document fragment (13.4, the fragment parsing algorithm). `quirks`
/// is the mode of the context element's document.
pub fn parse_fragment(
    heap: &mut Heap,
    context: Gc<Node>,
    input: &[u16],
    scripting: bool,
    quirks: QuirksMode,
) -> Gc<Node> {
    let document = Node::document(heap);
    heap.get_mut(document).set_quirks(quirks);
    let fragment = Node::fragment(heap);
    let root = Node::element(heap, Namespace::Html, "html".into(), Vec::new());
    tree::append(heap, document, root);
    let mut parser = Parser::new(heap, document, scripting);
    parser.context = Some(context);
    parser.root = Some((root, fragment));
    parser.open.push(root);
    let element = parser.open_element(context);
    let state = match (
        element.namespace,
        element.local_name.to_string_lossy().as_str(),
    ) {
        (Namespace::Html, "title" | "textarea") => State::Rcdata,
        (Namespace::Html, "style" | "xmp" | "iframe" | "noembed" | "noframes") => State::Rawtext,
        (Namespace::Html, "script") => State::ScriptData,
        (Namespace::Html, "noscript") if scripting => State::Rawtext,
        (Namespace::Html, "plaintext") => State::Plaintext,
        _ => State::Data,
    };
    parser.tokenizer.set_state(state);
    if parser.is_html(context, "template") {
        parser.templates.push(Mode::InTemplate);
    }
    parser.reset_insertion_mode();
    let mut node = Some(context);
    while let Some(at) = node {
        if parser.is_html(at, "form") {
            parser.form = Some(at);
            break;
        }
        node = parser.heap.get(at).parent();
    }
    parser.run(input);
    fragment
}

struct Parser<'h> {
    heap: &'h mut Heap,
    tokenizer: Tokenizer,
    document: Gc<Node>,
    mode: Mode,
    original: Mode,
    templates: Vec<Mode>,
    open: Vec<Gc<Node>>,
    formatting: Vec<Entry>,
    head: Option<Gc<Node>>,
    form: Option<Gc<Node>>,
    frameset_ok: bool,
    foster: bool,
    scripting: bool,
    context: Option<Gc<Node>>,
    /// The fragment case: the root `html` element, and the fragment that
    /// takes what is inserted into it.
    root: Option<(Gc<Node>, Gc<Node>)>,
    table_text: Vec<u32>,
    pending: Option<(Location, Vec<u16>)>,
    /// The next token, if it is a line feed, is dropped (after `<pre>`).
    skip_lf: bool,
    /// The encoding the bytes of the document were decoded with, and how sure
    /// the parser is of it; `None` for text that came as text.
    encoding: Option<(Encoding, Confidence)>,
    /// The encoding a `<meta>` declared, to parse the bytes again with.
    restart: Option<Encoding>,
}

impl<'h> Parser<'h> {
    fn new(heap: &'h mut Heap, document: Gc<Node>, scripting: bool) -> Parser<'h> {
        Parser {
            heap,
            tokenizer: Tokenizer::new(),
            document,
            mode: Mode::Initial,
            original: Mode::Initial,
            templates: Vec::new(),
            open: Vec::new(),
            formatting: Vec::new(),
            head: None,
            form: None,
            frameset_ok: true,
            foster: false,
            scripting,
            context: None,
            root: None,
            table_text: Vec::new(),
            pending: None,
            skip_lf: false,
            encoding: None,
            restart: None,
        }
    }

    /// Parses the whole input: the tokenizer gives no token after the end of
    /// the file.
    fn run(&mut self, input: &[u16]) {
        self.tokenizer.push(input);
        self.tokenizer.finish();
        while let Some(token) = self.next_token() {
            self.step(token);
            if self.restart.is_some() {
                return;
            }
        }
    }

    /// The next token. CDATA sections open only while the adjusted current
    /// node is in SVG or MathML, so the tokenizer is told before each token.
    fn next_token(&mut self) -> Option<Token> {
        let foreign = self
            .adjusted_current()
            .is_some_and(|node| self.open_element(node).namespace != Namespace::Html);
        self.tokenizer.set_foreign(foreign);
        self.tokenizer.next_token()
    }

    fn step(&mut self, token: Token) {
        if !matches!(token, Token::Character(_)) {
            self.flush_text();
        }
        if core::mem::take(&mut self.skip_lf) && token == Token::Character(LF) {
            return;
        }
        self.dispatch(token);
    }

    /// Stops parsing (13.2.7, the end): every element leaves the stack.
    fn stop(&mut self) {
        self.open.clear();
    }

    // The nodes.

    fn element(&self, node: Gc<Node>) -> Option<&Element> {
        self.heap.get(node).as_element()
    }

    /// An element of the stack of open elements, or the context element:
    /// both hold only elements.
    fn open_element(&self, node: Gc<Node>) -> &Element {
        self.element(node)
            .expect("open elements and the context are elements")
    }

    fn is(&self, node: Gc<Node>, namespace: Namespace, name: &str) -> bool {
        self.element(node)
            .is_some_and(|element| element.is(namespace, name))
    }

    fn is_html(&self, node: Gc<Node>, name: &str) -> bool {
        self.is(node, Namespace::Html, name)
    }

    fn is_html_one_of(&self, node: Gc<Node>, names: &[&str]) -> bool {
        self.element(node).is_some_and(|element| {
            element.namespace == Namespace::Html
                && names.iter().any(|name| element.local_name.eq_str(name))
        })
    }

    fn current(&self) -> Gc<Node> {
        *self
            .open
            .last()
            .expect("the stack of open elements has the html element")
    }

    fn adjusted_current(&self) -> Option<Gc<Node>> {
        match self.context {
            Some(context) if self.open.len() == 1 => Some(context),
            _ => self.open.last().copied(),
        }
    }

    fn is_special(&self, node: Gc<Node>) -> bool {
        let element = self.open_element(node);
        let name = element.local_name.to_string_lossy();
        matches!(
            (element.namespace, name.as_str()),
            (
                Namespace::Html,
                "address"
                    | "applet"
                    | "area"
                    | "article"
                    | "aside"
                    | "base"
                    | "basefont"
                    | "bgsound"
                    | "blockquote"
                    | "body"
                    | "br"
                    | "button"
                    | "caption"
                    | "center"
                    | "col"
                    | "colgroup"
                    | "dd"
                    | "details"
                    | "dir"
                    | "div"
                    | "dl"
                    | "dt"
                    | "embed"
                    | "fieldset"
                    | "figcaption"
                    | "figure"
                    | "footer"
                    | "form"
                    | "frame"
                    | "frameset"
                    | "h1"
                    | "h2"
                    | "h3"
                    | "h4"
                    | "h5"
                    | "h6"
                    | "head"
                    | "header"
                    | "hgroup"
                    | "hr"
                    | "html"
                    | "iframe"
                    | "img"
                    | "input"
                    | "keygen"
                    | "li"
                    | "link"
                    | "listing"
                    | "main"
                    | "marquee"
                    | "menu"
                    | "meta"
                    | "nav"
                    | "noembed"
                    | "noframes"
                    | "noscript"
                    | "object"
                    | "ol"
                    | "p"
                    | "param"
                    | "plaintext"
                    | "pre"
                    | "script"
                    | "search"
                    | "section"
                    | "select"
                    | "source"
                    | "style"
                    | "summary"
                    | "table"
                    | "tbody"
                    | "td"
                    | "template"
                    | "textarea"
                    | "tfoot"
                    | "th"
                    | "thead"
                    | "title"
                    | "tr"
                    | "track"
                    | "ul"
                    | "wbr"
                    | "xmp"
            ) | (
                Namespace::MathMl,
                "mi" | "mo" | "mn" | "ms" | "mtext" | "annotation-xml"
            ) | (Namespace::Svg, "foreignObject" | "desc" | "title")
        )
    }

    fn is_mathml_text_integration_point(&self, node: Gc<Node>) -> bool {
        self.element(node).is_some_and(|element| {
            element.namespace == Namespace::MathMl
                && ["mi", "mo", "mn", "ms", "mtext"]
                    .iter()
                    .any(|name| element.local_name.eq_str(name))
        })
    }

    fn is_html_integration_point(&self, node: Gc<Node>) -> bool {
        let element = self.open_element(node);
        match element.namespace {
            Namespace::MathMl if element.local_name.eq_str("annotation-xml") => {
                element.attribute("encoding").is_some_and(|encoding| {
                    let encoding = encoding.to_string_lossy().to_ascii_lowercase();
                    encoding == "text/html" || encoding == "application/xhtml+xml"
                })
            }
            Namespace::Svg => ["foreignObject", "desc", "title"]
                .iter()
                .any(|name| element.local_name.eq_str(name)),
            _ => false,
        }
    }

    /// Whether `node` ends a scope of `kind` (13.2.4.2).
    fn is_scope_boundary(&self, node: Gc<Node>, kind: Scope) -> bool {
        let element = self.open_element(node);
        let name = element.local_name.to_string_lossy();
        let html = element.namespace == Namespace::Html;
        if let Scope::Table = kind {
            return html && matches!(name.as_str(), "html" | "table" | "template");
        }
        let default = matches!(
            (element.namespace, name.as_str()),
            (
                Namespace::Html,
                "applet"
                    | "caption"
                    | "html"
                    | "table"
                    | "td"
                    | "th"
                    | "marquee"
                    | "object"
                    | "select"
                    | "template"
            ) | (
                Namespace::MathMl,
                "mi" | "mo" | "mn" | "ms" | "mtext" | "annotation-xml"
            ) | (Namespace::Svg, "foreignObject" | "desc" | "title")
        );
        default
            || match kind {
                Scope::ListItem => html && matches!(name.as_str(), "ol" | "ul"),
                Scope::Button => html && name == "button",
                _ => false,
            }
    }

    /// Whether the stack has an element `target` accepts in the scope `kind`.
    /// The html element at the bottom ends every scope.
    fn in_scope(&self, kind: Scope, target: impl Fn(&Self, Gc<Node>) -> bool) -> bool {
        self.open
            .iter()
            .rev()
            .find(|&&node| target(self, node) || self.is_scope_boundary(node, kind))
            .is_some_and(|&node| target(self, node))
    }

    fn html_in_scope(&self, name: &str, kind: Scope) -> bool {
        self.in_scope(kind, |parser, node| parser.is_html(node, name))
    }

    fn has_template(&self) -> bool {
        self.open.iter().any(|&node| self.is_html(node, "template"))
    }

    /// 13.2.4.4: inside a template, a form element is no form pointer.
    fn parsing_template_contents(&self) -> bool {
        self.has_template()
            || self
                .context
                .is_some_and(|context| self.is_html(context, "template"))
    }

    fn in_formatting(&self, node: Gc<Node>) -> Option<usize> {
        self.formatting
            .iter()
            .position(|entry| matches!(entry, Entry::Element(element, _) if *element == node))
    }

    // Inserting.

    /// 13.2.6.1: where a node goes, foster parented out of a table when
    /// foster parenting is on.
    fn appropriate_place(&self, target: Option<Gc<Node>>) -> Location {
        let target = target.unwrap_or_else(|| self.current());
        let (parent, before) = if self.foster
            && self.is_html_one_of(target, &["table", "tbody", "tfoot", "thead", "tr"])
        {
            let last = self
                .open
                .iter()
                .rposition(|&node| self.is_html_one_of(node, &["template", "table"]));
            match last {
                None => return (self.open[0], None),
                Some(at) if self.is_html(self.open[at], "template") => (self.open[at], None),
                Some(at) => match self.heap.get(self.open[at]).parent() {
                    Some(parent) => (parent, Some(self.open[at])),
                    None => (self.open[at - 1], None),
                },
            }
        } else {
            (target, None)
        };
        match self
            .element(parent)
            .and_then(|element| element.template_contents)
        {
            Some(contents) => (contents, None),
            None => (parent, before),
        }
    }

    /// The fragment case sends what goes into the root `html` element into
    /// the fragment.
    fn adjusted(&self, location: Location) -> Location {
        match self.root {
            Some((root, fragment)) if location.0 == root => (fragment, None),
            _ => location,
        }
    }

    fn insert_at(&mut self, node: Gc<Node>, location: Option<Location>) {
        let location = location.unwrap_or_else(|| self.appropriate_place(None));
        let (parent, before) = self.adjusted(location);
        tree::insert(self.heap, parent, node, before);
    }

    fn insert_element(
        &mut self,
        namespace: Namespace,
        name: Str,
        attributes: Vec<Attribute>,
    ) -> Gc<Node> {
        self.flush_text();
        let element = Node::element(self.heap, namespace, name, attributes);
        self.insert_at(element, None);
        self.open.push(element);
        element
    }

    fn insert_html(&mut self, tag: &Tag) -> Gc<Node> {
        self.insert_element(Namespace::Html, tag.name.clone(), html_attributes(tag))
    }

    /// An HTML element for a start tag of `name` with no attributes.
    fn insert_html_named(&mut self, name: &str) -> Gc<Node> {
        self.insert_element(Namespace::Html, name.into(), Vec::new())
    }

    fn insert_foreign(&mut self, tag: &Tag, namespace: Namespace) -> Gc<Node> {
        let attributes = foreign_attributes(tag, namespace);
        self.insert_element(namespace, tag.name.clone(), attributes)
    }

    fn insert_character(&mut self, point: u32) {
        let mut units = Vec::new();
        push_point(&mut units, point);
        self.insert_characters(&units);
    }

    fn insert_characters(&mut self, units: &[u16]) {
        let location = self.adjusted(self.appropriate_place(None));
        match &mut self.pending {
            Some((at, text)) if *at == location => text.extend_from_slice(units),
            _ => {
                self.flush_text();
                // A document takes no text: what would go there is dropped.
                if !matches!(self.heap.get(location.0).kind, NodeKind::Document { .. }) {
                    self.pending = Some((location, units.to_vec()));
                }
            }
        }
    }

    /// The pending text joins the text node before its place, or becomes one.
    fn flush_text(&mut self) {
        let Some(((parent, before), data)) = self.pending.take() else {
            return;
        };
        let previous = match before {
            Some(before) => self.heap.get(before).previous_sibling(),
            None => self.heap.get(parent).last_child(),
        };
        if let Some(text) = previous.and_then(|previous| self.heap.get_mut(previous).as_text_mut())
        {
            let joined: Vec<u16> = text.units().chain(data).collect();
            *text = Str::from_units(&joined);
            return;
        }
        let text = Node::text(self.heap, Str::from_units(&data));
        tree::insert(self.heap, parent, text, before);
    }

    fn insert_comment(&mut self, data: Str, location: Option<Location>) {
        let comment = Node::comment(self.heap, data);
        self.insert_at(comment, location);
    }

    fn insert_instruction(&mut self, target: Str, data: Str, location: Option<Location>) {
        let instruction = Node::processing_instruction(self.heap, target, data);
        self.insert_at(instruction, location);
    }

    /// The document itself, as the place a comment or a doctype goes.
    fn at_document(&self) -> Option<Location> {
        Some((self.document, None))
    }

    // The stack and the list.

    fn pop_until_html(&mut self, name: &str) {
        while let Some(node) = self.open.pop() {
            if self.is_html(node, name) {
                break;
            }
        }
    }

    fn pop_until_html_one_of(&mut self, names: &[&str]) {
        while let Some(node) = self.open.pop() {
            if self.is_html_one_of(node, names) {
                break;
            }
        }
    }

    fn remove_from_stack(&mut self, node: Gc<Node>) {
        if let Some(at) = self.open.iter().rposition(|&open| open == node) {
            self.open.remove(at);
        }
    }

    fn generate_implied_end_tags(&mut self, except: Option<&str>) {
        const IMPLIED: [&str; 10] = [
            "dd", "dt", "li", "optgroup", "option", "p", "rb", "rp", "rt", "rtc",
        ];
        loop {
            let current = self.current();
            let implied = self.is_html_one_of(current, &IMPLIED);
            if !implied || except.is_some_and(|name| self.is_html(current, name)) {
                return;
            }
            self.open.pop();
        }
    }

    fn generate_all_implied_end_tags_thoroughly(&mut self) {
        const THOROUGH: [&str; 18] = [
            "caption", "colgroup", "dd", "dt", "li", "optgroup", "option", "p", "rb", "rp", "rt",
            "rtc", "tbody", "td", "tfoot", "th", "thead", "tr",
        ];
        while self.is_html_one_of(self.current(), &THOROUGH) {
            self.open.pop();
        }
    }

    fn close_p(&mut self) {
        self.generate_implied_end_tags(Some("p"));
        self.pop_until_html("p");
    }

    fn close_p_in_button_scope(&mut self) {
        if self.html_in_scope("p", Scope::Button) {
            self.close_p();
        }
    }

    /// Pushes onto the list of active formatting elements, with the Noah's
    /// Ark clause: at most three alike after the last marker.
    fn push_formatting(&mut self, element: Gc<Node>, tag: Tag) {
        let mut alike = 0;
        let mut earliest = None;
        for (at, entry) in self.formatting.iter().enumerate().rev() {
            match entry {
                Entry::Marker => break,
                Entry::Element(_, other)
                    if other.name == tag.name && same_attributes(other, &tag) =>
                {
                    alike += 1;
                    earliest = Some(at);
                }
                Entry::Element(..) => {}
            }
        }
        if let (3.., Some(at)) = (alike, earliest) {
            self.formatting.remove(at);
        }
        self.formatting.push(Entry::Element(element, tag));
    }

    fn is_marker_or_open(&self, entry: &Entry) -> bool {
        match entry {
            Entry::Marker => true,
            Entry::Element(element, _) => self.open.contains(element),
        }
    }

    fn reconstruct_formatting(&mut self) {
        match self.formatting.last() {
            None => return,
            Some(last) if self.is_marker_or_open(last) => return,
            Some(_) => {}
        }
        let mut at = self.formatting.len() - 1;
        while at > 0 && !self.is_marker_or_open(&self.formatting[at - 1]) {
            at -= 1;
        }
        for at in at..self.formatting.len() {
            let tag = self.formatting[at].tag().clone();
            let element = self.insert_html(&tag);
            self.formatting[at] = Entry::Element(element, tag);
        }
    }

    fn clear_formatting_to_marker(&mut self) {
        while let Some(entry) = self.formatting.pop() {
            if let Entry::Marker = entry {
                break;
            }
        }
    }

    /// 13.2.6.4.7, the adoption agency algorithm, run for an end tag and for
    /// the start tags `a` and `nobr` that close an open one.
    fn adoption_agency(&mut self, subject: &str) {
        let current = self.current();
        if self.is_html(current, subject) && self.in_formatting(current).is_none() {
            self.open.pop();
            return;
        }
        for _ in 0..8 {
            let found = self.formatting.iter().rev().find_map(|entry| match entry {
                Entry::Element(element, tag) if tag.name.eq_str(subject) => Some(Some(*element)),
                Entry::Marker => Some(None),
                Entry::Element(..) => None,
            });
            let Some(Some(formatting_element)) = found else {
                self.any_other_end_tag(subject);
                return;
            };
            let Some(stack_at) = self
                .open
                .iter()
                .rposition(|&node| node == formatting_element)
            else {
                let at = self
                    .in_formatting(formatting_element)
                    .expect("it was just found");
                self.formatting.remove(at);
                return;
            };
            if !self.in_scope(Scope::Default, |_, node| node == formatting_element) {
                return;
            }
            let furthest =
                (stack_at + 1..self.open.len()).find(|&at| self.is_special(self.open[at]));
            let Some(furthest_at) = furthest else {
                self.open.truncate(stack_at);
                let at = self
                    .in_formatting(formatting_element)
                    .expect("it was just found");
                self.formatting.remove(at);
                return;
            };
            let furthest_block = self.open[furthest_at];
            let common_ancestor = self.open[stack_at - 1];
            // The bookmark: the new formatting element goes after this one,
            // or in the place of the old one while it is `None`.
            let mut bookmark = None;
            let mut node_at = furthest_at;
            let mut last_node = furthest_block;
            let mut inner = 0;
            loop {
                inner += 1;
                node_at -= 1;
                let node = self.open[node_at];
                if node == formatting_element {
                    break;
                }
                if inner > 3
                    && let Some(at) = self.in_formatting(node)
                {
                    self.formatting.remove(at);
                }
                let Some(entry_at) = self.in_formatting(node) else {
                    self.open.remove(node_at);
                    continue;
                };
                let tag = self.formatting[entry_at].tag().clone();
                let element = Node::element(
                    self.heap,
                    Namespace::Html,
                    tag.name.clone(),
                    html_attributes(&tag),
                );
                self.formatting[entry_at] = Entry::Element(element, tag);
                self.open[node_at] = element;
                if bookmark.is_none() {
                    bookmark = Some(element);
                }
                tree::append(self.heap, element, last_node);
                last_node = element;
            }
            let (parent, before) = self.adjusted(self.appropriate_place(Some(common_ancestor)));
            tree::insert(self.heap, parent, last_node, before);
            let listed = self
                .in_formatting(formatting_element)
                .expect("still listed");
            let tag = self.formatting[listed].tag().clone();
            let new_element = Node::element(
                self.heap,
                Namespace::Html,
                tag.name.clone(),
                html_attributes(&tag),
            );
            tree::move_children(self.heap, furthest_block, new_element);
            tree::append(self.heap, furthest_block, new_element);
            let old_at = self
                .in_formatting(formatting_element)
                .expect("still listed");
            self.formatting.remove(old_at);
            let insert_at = match bookmark {
                Some(after) => self.in_formatting(after).expect("the bookmark is listed") + 1,
                None => old_at,
            };
            self.formatting
                .insert(insert_at, Entry::Element(new_element, tag));
            self.remove_from_stack(formatting_element);
            let below = self
                .open
                .iter()
                .position(|&node| node == furthest_block)
                .expect("the furthest block stays open");
            self.open.insert(below + 1, new_element);
        }
    }

    fn reset_insertion_mode(&mut self) {
        for at in (0..self.open.len()).rev() {
            let last = at == 0;
            let node = match self.context {
                Some(context) if last => context,
                _ => self.open[at],
            };
            let name = match self.element(node) {
                Some(element) if element.namespace == Namespace::Html => {
                    element.local_name.to_string_lossy()
                }
                _ => String::new(),
            };
            self.mode = match name.as_str() {
                "td" | "th" if !last => Mode::InCell,
                "tr" => Mode::InRow,
                "tbody" | "thead" | "tfoot" => Mode::InTableBody,
                "caption" => Mode::InCaption,
                "colgroup" => Mode::InColumnGroup,
                "table" => Mode::InTable,
                "template" => *self.templates.last().expect("a template has its mode"),
                "head" if !last => Mode::InHead,
                "body" => Mode::InBody,
                "frameset" => Mode::InFrameset,
                "html" if self.head.is_none() => Mode::BeforeHead,
                "html" => Mode::AfterHead,
                _ if last => Mode::InBody,
                _ => continue,
            };
            return;
        }
    }

    fn clear_back_to(&mut self, names: &[&str]) {
        while !self.is_html_one_of(self.current(), names) {
            self.open.pop();
        }
    }

    // The dispatcher.

    fn dispatch(&mut self, token: Token) {
        let html = match self.adjusted_current() {
            None => true,
            Some(node) => {
                let element = self.open_element(node);
                element.namespace == Namespace::Html
                    || (self.is_mathml_text_integration_point(node)
                        && match &token {
                            Token::StartTag(tag) => {
                                !tag.name.eq_str("mglyph") && !tag.name.eq_str("malignmark")
                            }
                            Token::Character(_) => true,
                            _ => false,
                        })
                    || (element.is(Namespace::MathMl, "annotation-xml")
                        && matches!(&token, Token::StartTag(tag) if tag.name.eq_str("svg")))
                    || (self.is_html_integration_point(node)
                        && matches!(token, Token::StartTag(_) | Token::Character(_)))
            }
        };
        if html {
            self.process(token);
        } else {
            self.foreign(token);
        }
    }

    fn process(&mut self, token: Token) {
        match self.mode {
            Mode::Initial => self.initial(token),
            Mode::BeforeHtml => self.before_html(token),
            Mode::BeforeHead => self.before_head(token),
            Mode::InHead => self.in_head(token),
            Mode::InHeadNoscript => self.in_head_noscript(token),
            Mode::AfterHead => self.after_head(token),
            Mode::InBody => self.in_body(token),
            Mode::Text => self.text(token),
            Mode::InTable => self.in_table(token),
            Mode::InTableText => self.in_table_text(token),
            Mode::InCaption => self.in_caption(token),
            Mode::InColumnGroup => self.in_column_group(token),
            Mode::InTableBody => self.in_table_body(token),
            Mode::InRow => self.in_row(token),
            Mode::InCell => self.in_cell(token),
            Mode::InTemplate => self.in_template(token),
            Mode::AfterBody => self.after_body(token),
            Mode::InFrameset => self.in_frameset(token),
            Mode::AfterFrameset => self.after_frameset(token),
            Mode::AfterAfterBody => self.after_after_body(token),
            Mode::AfterAfterFrameset => self.after_after_frameset(token),
        }
    }

    /// Switches the mode and processes the token again.
    fn reprocess(&mut self, mode: Mode, token: Token) {
        self.mode = mode;
        self.dispatch(token);
    }

    // The insertion modes.

    fn initial(&mut self, token: Token) {
        match token {
            Token::Character(point) if is_whitespace(point) => {}
            Token::Comment(data) => self.insert_comment(data, self.at_document()),
            Token::ProcessingInstruction { target, data } => {
                self.insert_instruction(target, data, self.at_document());
            }
            Token::Doctype(doctype) => {
                let text = |value: &Option<Str>| value.clone().unwrap_or_else(|| "".into());
                let node = Node::doctype(
                    self.heap,
                    DocumentType {
                        name: text(&doctype.name),
                        public_id: text(&doctype.public_id),
                        system_id: text(&doctype.system_id),
                    },
                );
                tree::append(self.heap, self.document, node);
                self.set_quirks(quirks_of(&doctype));
                self.mode = Mode::BeforeHtml;
            }
            token => {
                self.set_quirks(QuirksMode::Quirks);
                self.reprocess(Mode::BeforeHtml, token);
            }
        }
    }

    fn set_quirks(&mut self, quirks: QuirksMode) {
        self.heap.get_mut(self.document).set_quirks(quirks);
    }

    fn quirks(&self) -> QuirksMode {
        self.heap.get(self.document).quirks()
    }

    fn before_html(&mut self, token: Token) {
        match token {
            Token::Doctype(_) => {}
            Token::Comment(data) => self.insert_comment(data, self.at_document()),
            Token::ProcessingInstruction { target, data } => {
                self.insert_instruction(target, data, self.at_document());
            }
            Token::Character(point) if is_whitespace(point) => {}
            Token::StartTag(tag) if tag.name.eq_str("html") => {
                let element = Node::element(
                    self.heap,
                    Namespace::Html,
                    tag.name.clone(),
                    html_attributes(&tag),
                );
                tree::append(self.heap, self.document, element);
                self.open.push(element);
                self.mode = Mode::BeforeHead;
            }
            Token::EndTag(tag) if !is_one_of(&tag, &["head", "body", "html", "br"]) => {}
            token => {
                let element = Node::element(self.heap, Namespace::Html, "html".into(), Vec::new());
                tree::append(self.heap, self.document, element);
                self.open.push(element);
                self.reprocess(Mode::BeforeHead, token);
            }
        }
    }

    fn before_head(&mut self, token: Token) {
        match token {
            Token::Character(point) if is_whitespace(point) => {}
            Token::Comment(data) => self.insert_comment(data, None),
            Token::ProcessingInstruction { target, data } => {
                self.insert_instruction(target, data, None)
            }
            Token::Doctype(_) => {}
            Token::StartTag(tag) if tag.name.eq_str("html") => self.in_body(Token::StartTag(tag)),
            Token::StartTag(tag) if tag.name.eq_str("head") => {
                self.head = Some(self.insert_html(&tag));
                self.mode = Mode::InHead;
            }
            Token::EndTag(tag) if !is_one_of(&tag, &["head", "body", "html", "br"]) => {}
            token => {
                self.head = Some(self.insert_html_named("head"));
                self.reprocess(Mode::InHead, token);
            }
        }
    }

    fn in_head(&mut self, token: Token) {
        match token {
            Token::Character(point) if is_whitespace(point) => self.insert_character(point),
            Token::Comment(data) => self.insert_comment(data, None),
            Token::ProcessingInstruction { target, data } => {
                self.insert_instruction(target, data, None)
            }
            Token::Doctype(_) => {}
            Token::StartTag(tag) => {
                let name = tag.name.to_string_lossy();
                match name.as_str() {
                    "html" => self.in_body(Token::StartTag(tag)),
                    "base" | "basefont" | "bgsound" | "link" => {
                        self.insert_html(&tag);
                        self.open.pop();
                    }
                    "meta" => {
                        let meta = self.insert_html(&tag);
                        self.open.pop();
                        self.declared_encoding(meta);
                    }
                    "title" => self.text_element(&tag, State::Rcdata),
                    "noscript" if self.scripting => self.text_element(&tag, State::Rawtext),
                    "noframes" | "style" => self.text_element(&tag, State::Rawtext),
                    "noscript" => {
                        self.insert_html(&tag);
                        self.mode = Mode::InHeadNoscript;
                    }
                    "script" => self.text_element(&tag, State::ScriptData),
                    "template" => {
                        self.insert_html(&tag);
                        self.formatting.push(Entry::Marker);
                        self.frameset_ok = false;
                        self.mode = Mode::InTemplate;
                        self.templates.push(Mode::InTemplate);
                    }
                    "head" => {}
                    _ => self.leave_head(Token::StartTag(tag)),
                }
            }
            Token::EndTag(tag) => {
                let name = tag.name.to_string_lossy();
                match name.as_str() {
                    "head" => {
                        self.open.pop();
                        self.mode = Mode::AfterHead;
                    }
                    "body" | "html" | "br" => self.leave_head(Token::EndTag(tag)),
                    "template" => self.end_template(),
                    _ => {}
                }
            }
            token => self.leave_head(token),
        }
    }

    /// A `<meta>` that declares an encoding while the parser is not sure of
    /// its own: `charset`, or `content` with `http-equiv="Content-Type"`.
    fn declared_encoding(&mut self, meta: Gc<Node>) {
        let Some((current, Confidence::Tentative)) = self.encoding else {
            return;
        };
        let element = self.open_element(meta);
        let declared = element
            .attribute("charset")
            .and_then(latin1)
            .and_then(|label| Encoding::for_label(&label))
            .or_else(|| {
                let pragma = element.attribute("http-equiv")?;
                if !pragma
                    .to_string_lossy()
                    .eq_ignore_ascii_case("content-type")
                {
                    return None;
                }
                encoding_in_content(&latin1(element.attribute("content")?)?)
            });
        if let Some(declared) = declared {
            self.change_encoding(current, declared);
        }
    }

    /// 13.2.3.4, changing the encoding while parsing: the declared encoding
    /// becomes certain, and when it is not the one in use the bytes are parsed
    /// again with it. Text in UTF-16 cannot have declared anything else.
    fn change_encoding(&mut self, current: Encoding, declared: Encoding) {
        self.encoding = Some((current, Confidence::Certain));
        if matches!(current, Encoding::Utf16Be | Encoding::Utf16Le) {
            return;
        }
        let declared = match declared {
            Encoding::Utf16Be | Encoding::Utf16Le => Encoding::Utf8,
            Encoding::XUserDefined => Encoding::Windows1252,
            declared => declared,
        };
        if declared != current {
            self.restart = Some(declared);
        }
    }

    fn leave_head(&mut self, token: Token) {
        self.open.pop();
        self.reprocess(Mode::AfterHead, token);
    }

    /// 13.2.6.2: an element whose content is text, RCDATA or raw text, and
    /// script data for `<script>`.
    fn text_element(&mut self, tag: &Tag, state: State) {
        self.insert_html(tag);
        self.tokenizer.set_state(state);
        self.original = self.mode;
        self.mode = Mode::Text;
    }

    fn end_template(&mut self) {
        if !self.has_template() {
            return;
        }
        self.generate_all_implied_end_tags_thoroughly();
        self.pop_until_html("template");
        self.clear_formatting_to_marker();
        self.templates.pop();
        self.reset_insertion_mode();
    }

    fn in_head_noscript(&mut self, token: Token) {
        match token {
            Token::Doctype(_) => {}
            Token::StartTag(tag) if tag.name.eq_str("html") => self.in_body(Token::StartTag(tag)),
            Token::EndTag(tag) if tag.name.eq_str("noscript") => {
                self.open.pop();
                self.mode = Mode::InHead;
            }
            Token::Character(point) if is_whitespace(point) => self.in_head(token),
            Token::Comment(_) | Token::ProcessingInstruction { .. } => self.in_head(token),
            Token::StartTag(tag)
                if is_one_of(
                    &tag,
                    &["basefont", "bgsound", "link", "meta", "noframes", "style"],
                ) =>
            {
                self.in_head(Token::StartTag(tag));
            }
            Token::StartTag(tag) if is_one_of(&tag, &["head", "noscript"]) => {}
            Token::EndTag(tag) if !tag.name.eq_str("br") => {}
            token => {
                self.open.pop();
                self.reprocess(Mode::InHead, token);
            }
        }
    }

    fn after_head(&mut self, token: Token) {
        match token {
            Token::Character(point) if is_whitespace(point) => self.insert_character(point),
            Token::Comment(data) => self.insert_comment(data, None),
            Token::ProcessingInstruction { target, data } => {
                self.insert_instruction(target, data, None)
            }
            Token::Doctype(_) => {}
            Token::StartTag(tag) if tag.name.eq_str("html") => self.in_body(Token::StartTag(tag)),
            Token::StartTag(tag) if tag.name.eq_str("body") => {
                self.insert_html(&tag);
                self.frameset_ok = false;
                self.mode = Mode::InBody;
            }
            Token::StartTag(tag) if tag.name.eq_str("frameset") => {
                self.insert_html(&tag);
                self.mode = Mode::InFrameset;
            }
            Token::StartTag(tag)
                if is_one_of(
                    &tag,
                    &[
                        "base", "basefont", "bgsound", "link", "meta", "noframes", "script",
                        "style", "template", "title",
                    ],
                ) =>
            {
                let head = self.head.expect("after head there is a head");
                self.open.push(head);
                self.in_head(Token::StartTag(tag));
                self.remove_from_stack(head);
            }
            Token::EndTag(tag) if tag.name.eq_str("template") => self.in_head(Token::EndTag(tag)),
            Token::StartTag(tag) if tag.name.eq_str("head") => {}
            Token::EndTag(tag) if !is_one_of(&tag, &["body", "html", "br"]) => {}
            token => {
                self.insert_html_named("body");
                self.frameset_ok = true;
                self.reprocess(Mode::InBody, token);
            }
        }
    }

    fn in_body(&mut self, token: Token) {
        match token {
            Token::Character(0) => {}
            Token::Character(point) => {
                self.reconstruct_formatting();
                self.insert_character(point);
                if !is_whitespace(point) {
                    self.frameset_ok = false;
                }
            }
            Token::Comment(data) => self.insert_comment(data, None),
            Token::ProcessingInstruction { target, data } => {
                self.insert_instruction(target, data, None)
            }
            Token::Doctype(_) => {}
            Token::StartTag(tag) => self.in_body_start(tag),
            Token::EndTag(tag) => self.in_body_end(tag),
            Token::Eof => {
                if self.templates.is_empty() {
                    self.stop();
                } else {
                    self.in_template(Token::Eof);
                }
            }
        }
    }

    fn in_body_start(&mut self, tag: Tag) {
        let name = tag.name.to_string_lossy();
        match name.as_str() {
            "html" => {
                if !self.has_template() {
                    self.add_missing_attributes(self.open[0], &tag);
                }
            }
            "base" | "basefont" | "bgsound" | "link" | "meta" | "noframes" | "script" | "style"
            | "template" | "title" => self.in_head(Token::StartTag(tag)),
            "body" => {
                let body = self
                    .open
                    .get(1)
                    .copied()
                    .filter(|&body| self.is_html(body, "body"));
                if let Some(body) = body.filter(|_| !self.has_template()) {
                    self.frameset_ok = false;
                    self.add_missing_attributes(body, &tag);
                }
            }
            "frameset" => {
                let body = self
                    .open
                    .get(1)
                    .copied()
                    .filter(|&body| self.is_html(body, "body"));
                if let Some(body) = body.filter(|_| self.frameset_ok) {
                    tree::remove(self.heap, body);
                    self.open.truncate(1);
                    self.insert_html(&tag);
                    self.mode = Mode::InFrameset;
                }
            }
            "address" | "article" | "aside" | "blockquote" | "center" | "details" | "dialog"
            | "dir" | "div" | "dl" | "fieldset" | "figcaption" | "figure" | "footer" | "header"
            | "hgroup" | "main" | "menu" | "nav" | "ol" | "p" | "search" | "section"
            | "summary" | "ul" => {
                self.close_p_in_button_scope();
                self.insert_html(&tag);
            }
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                self.close_p_in_button_scope();
                if self.is_html_one_of(self.current(), &["h1", "h2", "h3", "h4", "h5", "h6"]) {
                    self.open.pop();
                }
                self.insert_html(&tag);
            }
            "pre" | "listing" => {
                self.close_p_in_button_scope();
                self.insert_html(&tag);
                self.skip_lf = true;
                self.frameset_ok = false;
            }
            "form" => {
                let inside_template = self.parsing_template_contents();
                if self.form.is_none() || inside_template {
                    self.close_p_in_button_scope();
                    let form = self.insert_html(&tag);
                    if !inside_template {
                        self.form = Some(form);
                    }
                }
            }
            "li" => {
                self.frameset_ok = false;
                for at in (0..self.open.len()).rev() {
                    let node = self.open[at];
                    if self.is_html(node, "li") {
                        self.generate_implied_end_tags(Some("li"));
                        self.pop_until_html("li");
                        break;
                    }
                    if self.is_special(node) && !self.is_html_one_of(node, &["address", "div", "p"])
                    {
                        break;
                    }
                }
                self.close_p_in_button_scope();
                self.insert_html(&tag);
            }
            "dd" | "dt" => {
                self.frameset_ok = false;
                for at in (0..self.open.len()).rev() {
                    let node = self.open[at];
                    if let Some(item) = ["dd", "dt"]
                        .into_iter()
                        .find(|item| self.is_html(node, item))
                    {
                        self.generate_implied_end_tags(Some(item));
                        self.pop_until_html(item);
                        break;
                    }
                    if self.is_special(node) && !self.is_html_one_of(node, &["address", "div", "p"])
                    {
                        break;
                    }
                }
                self.close_p_in_button_scope();
                self.insert_html(&tag);
            }
            "plaintext" => {
                self.close_p_in_button_scope();
                self.insert_html(&tag);
                self.tokenizer.set_state(State::Plaintext);
            }
            "button" => {
                if self.html_in_scope("button", Scope::Default) {
                    self.generate_implied_end_tags(None);
                    self.pop_until_html("button");
                }
                self.reconstruct_formatting();
                self.insert_html(&tag);
                self.frameset_ok = false;
            }
            "a" => {
                let existing = self.formatting.iter().rev().find_map(|entry| match entry {
                    Entry::Element(element, tag) if tag.name.eq_str("a") => Some(Some(*element)),
                    Entry::Marker => Some(None),
                    Entry::Element(..) => None,
                });
                if let Some(Some(existing)) = existing {
                    self.adoption_agency("a");
                    if let Some(at) = self.in_formatting(existing) {
                        self.formatting.remove(at);
                    }
                    self.remove_from_stack(existing);
                }
                self.reconstruct_formatting();
                let element = self.insert_html(&tag);
                self.push_formatting(element, tag);
            }
            "b" | "big" | "code" | "em" | "font" | "i" | "s" | "small" | "strike" | "strong"
            | "tt" | "u" => {
                self.reconstruct_formatting();
                let element = self.insert_html(&tag);
                self.push_formatting(element, tag);
            }
            "nobr" => {
                self.reconstruct_formatting();
                if self.html_in_scope("nobr", Scope::Default) {
                    self.adoption_agency("nobr");
                    self.reconstruct_formatting();
                }
                let element = self.insert_html(&tag);
                self.push_formatting(element, tag);
            }
            "applet" | "marquee" | "object" => {
                self.reconstruct_formatting();
                self.insert_html(&tag);
                self.formatting.push(Entry::Marker);
                self.frameset_ok = false;
            }
            "table" => {
                if self.quirks() != QuirksMode::Quirks {
                    self.close_p_in_button_scope();
                }
                self.insert_html(&tag);
                self.frameset_ok = false;
                self.mode = Mode::InTable;
            }
            "area" | "br" | "embed" | "img" | "keygen" | "wbr" => self.void_element(&tag),
            "input" => {
                if self
                    .context
                    .is_some_and(|context| self.is_html(context, "select"))
                {
                    return;
                }
                if self.html_in_scope("select", Scope::Default) {
                    self.pop_until_html("select");
                }
                self.reconstruct_formatting();
                self.insert_html(&tag);
                self.open.pop();
                if !is_hidden_input(&tag) {
                    self.frameset_ok = false;
                }
            }
            "param" | "source" | "track" => {
                self.insert_html(&tag);
                self.open.pop();
            }
            "hr" => {
                self.close_p_in_button_scope();
                if self.html_in_scope("select", Scope::Default) {
                    self.generate_implied_end_tags(None);
                }
                self.insert_html(&tag);
                self.open.pop();
                self.frameset_ok = false;
            }
            "image" => {
                let mut tag = tag;
                tag.name = "img".into();
                self.dispatch(Token::StartTag(tag));
            }
            "textarea" => {
                self.insert_html(&tag);
                self.skip_lf = true;
                self.tokenizer.set_state(State::Rcdata);
                self.original = self.mode;
                self.frameset_ok = false;
                self.mode = Mode::Text;
            }
            "xmp" => {
                self.close_p_in_button_scope();
                self.reconstruct_formatting();
                self.frameset_ok = false;
                self.text_element(&tag, State::Rawtext);
            }
            "iframe" => {
                self.frameset_ok = false;
                self.text_element(&tag, State::Rawtext);
            }
            "noembed" => self.text_element(&tag, State::Rawtext),
            "noscript" if self.scripting => self.text_element(&tag, State::Rawtext),
            "select" => {
                if self
                    .context
                    .is_some_and(|context| self.is_html(context, "select"))
                {
                    return;
                }
                if self.html_in_scope("select", Scope::Default) {
                    self.pop_until_html("select");
                } else {
                    self.reconstruct_formatting();
                    self.insert_html(&tag);
                    self.frameset_ok = false;
                }
            }
            "option" => {
                if self.html_in_scope("select", Scope::Default) {
                    self.generate_implied_end_tags(Some("optgroup"));
                } else if self.is_html(self.current(), "option") {
                    self.open.pop();
                }
                self.reconstruct_formatting();
                self.insert_html(&tag);
            }
            "optgroup" => {
                if self.html_in_scope("select", Scope::Default) {
                    self.generate_implied_end_tags(None);
                } else if self.is_html(self.current(), "option") {
                    self.open.pop();
                }
                self.reconstruct_formatting();
                self.insert_html(&tag);
            }
            "rb" | "rtc" => {
                if self.html_in_scope("ruby", Scope::Default) {
                    self.generate_implied_end_tags(None);
                }
                self.insert_html(&tag);
            }
            "rp" | "rt" => {
                if self.html_in_scope("ruby", Scope::Default) {
                    self.generate_implied_end_tags(Some("rtc"));
                }
                self.insert_html(&tag);
            }
            "math" | "svg" => {
                self.reconstruct_formatting();
                let namespace = if name == "math" {
                    Namespace::MathMl
                } else {
                    Namespace::Svg
                };
                self.insert_foreign(&tag, namespace);
                if tag.self_closing {
                    self.open.pop();
                }
            }
            "caption" | "col" | "colgroup" | "frame" | "head" | "tbody" | "td" | "tfoot" | "th"
            | "thead" | "tr" => {}
            _ => {
                self.reconstruct_formatting();
                self.insert_html(&tag);
            }
        }
    }

    fn void_element(&mut self, tag: &Tag) {
        self.reconstruct_formatting();
        self.insert_html(tag);
        self.open.pop();
        self.frameset_ok = false;
    }

    fn add_missing_attributes(&mut self, node: Gc<Node>, tag: &Tag) {
        let element = self
            .heap
            .get_mut(node)
            .as_element_mut()
            .expect("the html and body elements are elements");
        for (name, value) in &tag.attributes {
            let present = element
                .attributes
                .iter()
                .any(|attribute| attribute.namespace.is_none() && attribute.local_name == *name);
            if !present {
                element
                    .attributes
                    .push(Attribute::new(name.clone(), value.clone()));
            }
        }
    }

    fn in_body_end(&mut self, tag: Tag) {
        let name = tag.name.to_string_lossy();
        match name.as_str() {
            "template" => self.in_head(Token::EndTag(tag)),
            "body" => {
                if self.html_in_scope("body", Scope::Default) {
                    self.mode = Mode::AfterBody;
                }
            }
            "html" => {
                if self.html_in_scope("body", Scope::Default) {
                    self.reprocess(Mode::AfterBody, Token::EndTag(tag));
                }
            }
            "address" | "article" | "aside" | "blockquote" | "button" | "center" | "details"
            | "dialog" | "dir" | "div" | "dl" | "fieldset" | "figcaption" | "figure" | "footer"
            | "header" | "hgroup" | "listing" | "main" | "menu" | "nav" | "ol" | "pre"
            | "search" | "section" | "select" | "summary" | "ul" => {
                if self.html_in_scope(&name, Scope::Default) {
                    self.generate_implied_end_tags(None);
                    self.pop_until_html(&name);
                }
            }
            "form" => {
                if self.parsing_template_contents() {
                    if self.html_in_scope("form", Scope::Default) {
                        self.generate_implied_end_tags(None);
                        self.pop_until_html("form");
                    }
                } else {
                    let node = self.form.take();
                    if let Some(node) =
                        node.filter(|&node| self.in_scope(Scope::Default, |_, open| open == node))
                    {
                        self.generate_implied_end_tags(None);
                        self.remove_from_stack(node);
                    }
                }
            }
            "p" => {
                if !self.html_in_scope("p", Scope::Button) {
                    self.insert_html_named("p");
                }
                self.close_p();
            }
            "li" => {
                if self.html_in_scope("li", Scope::ListItem) {
                    self.generate_implied_end_tags(Some("li"));
                    self.pop_until_html("li");
                }
            }
            "dd" | "dt" => {
                if self.html_in_scope(&name, Scope::Default) {
                    self.generate_implied_end_tags(Some(&name));
                    self.pop_until_html(&name);
                }
            }
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                const HEADINGS: [&str; 6] = ["h1", "h2", "h3", "h4", "h5", "h6"];
                if self.in_scope(Scope::Default, |parser, node| {
                    parser.is_html_one_of(node, &HEADINGS)
                }) {
                    self.generate_implied_end_tags(None);
                    self.pop_until_html_one_of(&HEADINGS);
                }
            }
            "a" | "b" | "big" | "code" | "em" | "font" | "i" | "nobr" | "s" | "small"
            | "strike" | "strong" | "tt" | "u" => {
                self.adoption_agency(&name);
            }
            "applet" | "marquee" | "object" => {
                if self.html_in_scope(&name, Scope::Default) {
                    self.generate_implied_end_tags(None);
                    self.pop_until_html(&name);
                    self.clear_formatting_to_marker();
                }
            }
            "br" => self.void_element(&Tag {
                name: "br".into(),
                attributes: Vec::new(),
                self_closing: false,
            }),
            _ => self.any_other_end_tag(&name),
        }
    }

    fn any_other_end_tag(&mut self, name: &str) {
        for at in (0..self.open.len()).rev() {
            let node = self.open[at];
            if self.is_html(node, name) {
                self.generate_implied_end_tags(Some(name));
                self.open.truncate(at);
                return;
            }
            if self.is_special(node) {
                return;
            }
        }
    }

    fn text(&mut self, token: Token) {
        match token {
            Token::Character(point) => self.insert_character(point),
            Token::Eof => {
                self.open.pop();
                let original = self.original;
                self.reprocess(original, Token::Eof);
            }
            _ => {
                self.open.pop();
                self.mode = self.original;
            }
        }
    }

    fn in_table(&mut self, token: Token) {
        match token {
            Token::Character(_)
                if self.is_html_one_of(
                    self.current(),
                    &["table", "tbody", "template", "tfoot", "thead", "tr"],
                ) =>
            {
                self.table_text.clear();
                self.original = self.mode;
                self.reprocess(Mode::InTableText, token);
            }
            Token::Comment(data) => self.insert_comment(data, None),
            Token::ProcessingInstruction { target, data } => {
                self.insert_instruction(target, data, None)
            }
            Token::Doctype(_) => {}
            Token::StartTag(tag) => {
                let name = tag.name.to_string_lossy();
                match name.as_str() {
                    "caption" => {
                        self.clear_back_to(&["table", "template", "html"]);
                        self.formatting.push(Entry::Marker);
                        self.insert_html(&tag);
                        self.mode = Mode::InCaption;
                    }
                    "colgroup" => {
                        self.clear_back_to(&["table", "template", "html"]);
                        self.insert_html(&tag);
                        self.mode = Mode::InColumnGroup;
                    }
                    "col" => {
                        self.clear_back_to(&["table", "template", "html"]);
                        self.insert_html_named("colgroup");
                        self.reprocess(Mode::InColumnGroup, Token::StartTag(tag));
                    }
                    "tbody" | "tfoot" | "thead" => {
                        self.clear_back_to(&["table", "template", "html"]);
                        self.insert_html(&tag);
                        self.mode = Mode::InTableBody;
                    }
                    "td" | "th" | "tr" => {
                        self.clear_back_to(&["table", "template", "html"]);
                        self.insert_html_named("tbody");
                        self.reprocess(Mode::InTableBody, Token::StartTag(tag));
                    }
                    "table" => {
                        if self.html_in_scope("table", Scope::Table) {
                            self.pop_until_html("table");
                            self.reset_insertion_mode();
                            self.dispatch(Token::StartTag(tag));
                        }
                    }
                    "style" | "script" | "template" => self.in_head(Token::StartTag(tag)),
                    "input" if is_hidden_input(&tag) => {
                        self.insert_html(&tag);
                        self.open.pop();
                    }
                    "form" => {
                        let inside_template = self.parsing_template_contents();
                        if self.form.is_none() || inside_template {
                            let form = self.insert_html(&tag);
                            if !inside_template {
                                self.form = Some(form);
                            }
                            self.open.pop();
                        }
                    }
                    _ => self.foster_parent(Token::StartTag(tag)),
                }
            }
            Token::EndTag(tag) => {
                let name = tag.name.to_string_lossy();
                match name.as_str() {
                    "table" => {
                        if self.html_in_scope("table", Scope::Table) {
                            self.pop_until_html("table");
                            self.reset_insertion_mode();
                        }
                    }
                    "body" | "caption" | "col" | "colgroup" | "html" | "tbody" | "td" | "tfoot"
                    | "th" | "thead" | "tr" => {}
                    "template" => self.in_head(Token::EndTag(tag)),
                    _ => self.foster_parent(Token::EndTag(tag)),
                }
            }
            Token::Eof => self.in_body(Token::Eof),
            token => self.foster_parent(token),
        }
    }

    /// In-body rules with foster parenting on: what does not belong in a
    /// table goes before it.
    fn foster_parent(&mut self, token: Token) {
        self.foster = true;
        self.in_body(token);
        self.foster = false;
    }

    fn in_table_text(&mut self, token: Token) {
        match token {
            Token::Character(0) => {}
            Token::Character(point) => self.table_text.push(point),
            token => {
                let text = core::mem::take(&mut self.table_text);
                if text.iter().any(|&point| !is_whitespace(point)) {
                    for point in text {
                        self.foster_parent(Token::Character(point));
                    }
                } else {
                    let mut units = Vec::new();
                    for point in text {
                        push_point(&mut units, point);
                    }
                    self.insert_characters(&units);
                }
                self.flush_text();
                let original = self.original;
                self.reprocess(original, token);
            }
        }
    }

    fn in_caption(&mut self, token: Token) {
        let closes = match &token {
            Token::EndTag(tag) if tag.name.eq_str("caption") => Some(false),
            Token::StartTag(tag)
                if is_one_of(
                    tag,
                    &[
                        "caption", "col", "colgroup", "tbody", "td", "tfoot", "th", "thead", "tr",
                    ],
                ) =>
            {
                Some(true)
            }
            Token::EndTag(tag) if tag.name.eq_str("table") => Some(true),
            Token::EndTag(tag)
                if is_one_of(
                    tag,
                    &[
                        "body", "col", "colgroup", "html", "tbody", "td", "tfoot", "th", "thead",
                        "tr",
                    ],
                ) =>
            {
                return;
            }
            _ => None,
        };
        let Some(again) = closes else {
            self.in_body(token);
            return;
        };
        if !self.html_in_scope("caption", Scope::Table) {
            return;
        }
        self.generate_implied_end_tags(None);
        self.pop_until_html("caption");
        self.clear_formatting_to_marker();
        self.mode = Mode::InTable;
        if again {
            self.dispatch(token);
        }
    }

    fn in_column_group(&mut self, token: Token) {
        match token {
            Token::Character(point) if is_whitespace(point) => self.insert_character(point),
            Token::Comment(data) => self.insert_comment(data, None),
            Token::ProcessingInstruction { target, data } => {
                self.insert_instruction(target, data, None)
            }
            Token::Doctype(_) => {}
            Token::StartTag(tag) if tag.name.eq_str("html") => self.in_body(Token::StartTag(tag)),
            Token::StartTag(tag) if tag.name.eq_str("col") => {
                self.insert_html(&tag);
                self.open.pop();
            }
            Token::EndTag(tag) if tag.name.eq_str("colgroup") => {
                if self.is_html(self.current(), "colgroup") {
                    self.open.pop();
                    self.mode = Mode::InTable;
                }
            }
            Token::EndTag(tag) if tag.name.eq_str("col") => {}
            Token::StartTag(tag) if tag.name.eq_str("template") => {
                self.in_head(Token::StartTag(tag))
            }
            Token::EndTag(tag) if tag.name.eq_str("template") => self.in_head(Token::EndTag(tag)),
            Token::Eof => self.in_body(Token::Eof),
            token => {
                if self.is_html(self.current(), "colgroup") {
                    self.open.pop();
                    self.reprocess(Mode::InTable, token);
                }
            }
        }
    }

    fn in_table_body(&mut self, token: Token) {
        const BODY_CONTEXT: [&str; 5] = ["tbody", "tfoot", "thead", "template", "html"];
        match token {
            Token::StartTag(tag) if tag.name.eq_str("tr") => {
                self.clear_back_to(&BODY_CONTEXT);
                self.insert_html(&tag);
                self.mode = Mode::InRow;
            }
            Token::StartTag(tag) if is_one_of(&tag, &["th", "td"]) => {
                self.clear_back_to(&BODY_CONTEXT);
                self.insert_html_named("tr");
                self.reprocess(Mode::InRow, Token::StartTag(tag));
            }
            Token::EndTag(tag) if is_one_of(&tag, &["tbody", "tfoot", "thead"]) => {
                if self.html_in_scope(&tag.name.to_string_lossy(), Scope::Table) {
                    self.clear_back_to(&BODY_CONTEXT);
                    self.open.pop();
                    self.mode = Mode::InTable;
                }
            }
            Token::StartTag(ref tag)
                if is_one_of(
                    tag,
                    &["caption", "col", "colgroup", "tbody", "tfoot", "thead"],
                ) =>
            {
                self.leave_table_body(token);
            }
            Token::EndTag(ref tag) if tag.name.eq_str("table") => self.leave_table_body(token),
            Token::EndTag(tag)
                if is_one_of(
                    &tag,
                    &[
                        "body", "caption", "col", "colgroup", "html", "td", "th", "tr",
                    ],
                ) => {}
            token => self.in_table(token),
        }
    }

    fn leave_table_body(&mut self, token: Token) {
        let any = self.in_scope(Scope::Table, |parser, node| {
            parser.is_html_one_of(node, &["tbody", "thead", "tfoot"])
        });
        if any {
            self.clear_back_to(&["tbody", "tfoot", "thead", "template", "html"]);
            self.open.pop();
            self.reprocess(Mode::InTable, token);
        }
    }

    fn in_row(&mut self, token: Token) {
        const ROW_CONTEXT: [&str; 3] = ["tr", "template", "html"];
        match token {
            Token::StartTag(tag) if is_one_of(&tag, &["th", "td"]) => {
                self.clear_back_to(&ROW_CONTEXT);
                self.insert_html(&tag);
                self.mode = Mode::InCell;
                self.formatting.push(Entry::Marker);
            }
            Token::EndTag(tag) if tag.name.eq_str("tr") => {
                if self.html_in_scope("tr", Scope::Table) {
                    self.clear_back_to(&ROW_CONTEXT);
                    self.open.pop();
                    self.mode = Mode::InTableBody;
                }
            }
            Token::StartTag(ref tag)
                if is_one_of(
                    tag,
                    &[
                        "caption", "col", "colgroup", "tbody", "tfoot", "thead", "tr",
                    ],
                ) =>
            {
                self.leave_row(token);
            }
            Token::EndTag(ref tag) if tag.name.eq_str("table") => self.leave_row(token),
            Token::EndTag(ref tag) if is_one_of(tag, &["tbody", "tfoot", "thead"]) => {
                if self.html_in_scope(&tag.name.to_string_lossy(), Scope::Table) {
                    self.leave_row(token);
                }
            }
            Token::EndTag(tag)
                if is_one_of(
                    &tag,
                    &["body", "caption", "col", "colgroup", "html", "td", "th"],
                ) => {}
            token => self.in_table(token),
        }
    }

    fn leave_row(&mut self, token: Token) {
        if self.html_in_scope("tr", Scope::Table) {
            self.clear_back_to(&["tr", "template", "html"]);
            self.open.pop();
            self.reprocess(Mode::InTableBody, token);
        }
    }

    fn in_cell(&mut self, token: Token) {
        match token {
            Token::EndTag(tag) if is_one_of(&tag, &["td", "th"]) => {
                let name = tag.name.to_string_lossy();
                if self.html_in_scope(&name, Scope::Table) {
                    self.generate_implied_end_tags(None);
                    self.pop_until_html(&name);
                    self.clear_formatting_to_marker();
                    self.mode = Mode::InRow;
                }
            }
            Token::StartTag(ref tag)
                if is_one_of(
                    tag,
                    &[
                        "caption", "col", "colgroup", "tbody", "td", "tfoot", "th", "thead", "tr",
                    ],
                ) =>
            {
                self.close_cell();
                self.dispatch(token);
            }
            Token::EndTag(tag)
                if is_one_of(&tag, &["body", "caption", "col", "colgroup", "html"]) => {}
            Token::EndTag(ref tag)
                if is_one_of(tag, &["table", "tbody", "tfoot", "thead", "tr"]) =>
            {
                if self.html_in_scope(&tag.name.to_string_lossy(), Scope::Table) {
                    self.close_cell();
                    self.dispatch(token);
                }
            }
            token => self.in_body(token),
        }
    }

    fn close_cell(&mut self) {
        self.generate_implied_end_tags(None);
        self.pop_until_html_one_of(&["td", "th"]);
        self.clear_formatting_to_marker();
        self.mode = Mode::InRow;
    }

    fn in_template(&mut self, token: Token) {
        match token {
            Token::Character(_)
            | Token::Comment(_)
            | Token::ProcessingInstruction { .. }
            | Token::Doctype(_) => {
                self.in_body(token);
            }
            Token::StartTag(ref tag)
                if is_one_of(
                    tag,
                    &[
                        "base", "basefont", "bgsound", "link", "meta", "noframes", "script",
                        "style", "template", "title",
                    ],
                ) =>
            {
                self.in_head(token);
            }
            Token::EndTag(ref tag) if tag.name.eq_str("template") => self.in_head(token),
            Token::StartTag(tag) => {
                let mode = match tag.name.to_string_lossy().as_str() {
                    "caption" | "colgroup" | "tbody" | "tfoot" | "thead" => Mode::InTable,
                    "col" => Mode::InColumnGroup,
                    "tr" => Mode::InTableBody,
                    "td" | "th" => Mode::InRow,
                    _ => Mode::InBody,
                };
                self.templates.pop();
                self.templates.push(mode);
                self.reprocess(mode, Token::StartTag(tag));
            }
            Token::EndTag(_) => {}
            Token::Eof => {
                if !self.has_template() {
                    self.stop();
                    return;
                }
                self.pop_until_html("template");
                self.clear_formatting_to_marker();
                self.templates.pop();
                self.reset_insertion_mode();
                self.dispatch(Token::Eof);
            }
        }
    }

    fn after_body(&mut self, token: Token) {
        match token {
            Token::Character(point) if is_whitespace(point) => self.in_body(token),
            Token::Comment(data) => self.insert_comment(data, Some((self.open[0], None))),
            Token::ProcessingInstruction { target, data } => {
                self.insert_instruction(target, data, Some((self.open[0], None)));
            }
            Token::Doctype(_) => {}
            Token::StartTag(ref tag) if tag.name.eq_str("html") => self.in_body(token),
            Token::EndTag(ref tag) if tag.name.eq_str("html") => {
                if self.context.is_none() {
                    self.mode = Mode::AfterAfterBody;
                }
            }
            Token::Eof => self.stop(),
            token => self.reprocess(Mode::InBody, token),
        }
    }

    fn in_frameset(&mut self, token: Token) {
        match token {
            Token::Character(point) if is_whitespace(point) => self.insert_character(point),
            Token::Comment(data) => self.insert_comment(data, None),
            Token::ProcessingInstruction { target, data } => {
                self.insert_instruction(target, data, None)
            }
            Token::StartTag(ref tag) if tag.name.eq_str("html") => self.in_body(token),
            Token::StartTag(tag) if tag.name.eq_str("frameset") => {
                self.insert_html(&tag);
            }
            Token::EndTag(tag) if tag.name.eq_str("frameset") => {
                if self.open.len() > 1 {
                    self.open.pop();
                    if self.context.is_none() && !self.is_html(self.current(), "frameset") {
                        self.mode = Mode::AfterFrameset;
                    }
                }
            }
            Token::StartTag(tag) if tag.name.eq_str("frame") => {
                self.insert_html(&tag);
                self.open.pop();
            }
            Token::StartTag(ref tag) if tag.name.eq_str("noframes") => self.in_head(token),
            Token::Eof => self.stop(),
            _ => {}
        }
    }

    fn after_frameset(&mut self, token: Token) {
        match token {
            Token::Character(point) if is_whitespace(point) => self.insert_character(point),
            Token::Comment(data) => self.insert_comment(data, None),
            Token::ProcessingInstruction { target, data } => {
                self.insert_instruction(target, data, None)
            }
            Token::StartTag(ref tag) if tag.name.eq_str("html") => self.in_body(token),
            Token::EndTag(ref tag) if tag.name.eq_str("html") => {
                self.mode = Mode::AfterAfterFrameset
            }
            Token::StartTag(ref tag) if tag.name.eq_str("noframes") => self.in_head(token),
            Token::Eof => self.stop(),
            _ => {}
        }
    }

    fn after_after_body(&mut self, token: Token) {
        match token {
            Token::Comment(data) => self.insert_comment(data, self.at_document()),
            Token::ProcessingInstruction { target, data } => {
                self.insert_instruction(target, data, self.at_document());
            }
            Token::Doctype(_) => self.in_body(token),
            Token::Character(point) if is_whitespace(point) => self.in_body(token),
            Token::StartTag(ref tag) if tag.name.eq_str("html") => self.in_body(token),
            Token::Eof => self.stop(),
            token => self.reprocess(Mode::InBody, token),
        }
    }

    fn after_after_frameset(&mut self, token: Token) {
        match token {
            Token::Comment(data) => self.insert_comment(data, self.at_document()),
            Token::ProcessingInstruction { target, data } => {
                self.insert_instruction(target, data, self.at_document());
            }
            Token::Doctype(_) => self.in_body(token),
            Token::Character(point) if is_whitespace(point) => self.in_body(token),
            Token::StartTag(ref tag) if tag.name.eq_str("html") => self.in_body(token),
            Token::Eof => self.stop(),
            Token::StartTag(ref tag) if tag.name.eq_str("noframes") => self.in_head(token),
            _ => {}
        }
    }

    /// 13.2.6.5, the rules for parsing tokens in foreign content.
    fn foreign(&mut self, token: Token) {
        match token {
            Token::Character(0) => self.insert_character(REPLACEMENT),
            Token::Character(point) => {
                self.insert_character(point);
                if !is_whitespace(point) {
                    self.frameset_ok = false;
                }
            }
            Token::Comment(data) => self.insert_comment(data, None),
            Token::ProcessingInstruction { target, data } => {
                self.insert_instruction(target, data, None)
            }
            Token::Doctype(_) => {}
            Token::StartTag(ref tag) if breaks_out(tag) => self.break_out(token),
            Token::EndTag(ref tag) if is_one_of(tag, &["br", "p"]) => self.break_out(token),
            Token::StartTag(mut tag) => {
                let node = self
                    .adjusted_current()
                    .expect("foreign content has a current node");
                let namespace = self.open_element(node).namespace;
                if namespace == Namespace::Svg {
                    let lossy = tag.name.to_string_lossy();
                    if let Some((_, fixed)) = SVG_TAGS.iter().find(|(from, _)| *from == lossy) {
                        tag.name = (*fixed).into();
                    }
                }
                self.insert_foreign(&tag, namespace);
                if tag.self_closing {
                    self.open.pop();
                }
            }
            Token::EndTag(tag) => {
                let name = tag.name.to_string_lossy();
                let mut at = self.open.len() - 1;
                loop {
                    let node = self.open[at];
                    if at == 0 {
                        return;
                    }
                    let lowered = self
                        .open_element(node)
                        .local_name
                        .to_string_lossy()
                        .to_ascii_lowercase();
                    if lowered == name {
                        self.open.truncate(at);
                        return;
                    }
                    at -= 1;
                    let node = self.open[at];
                    if self.open_element(node).namespace != Namespace::Html {
                        continue;
                    }
                    if self.is_html(node, "template") {
                        if name == "template" {
                            self.in_head(Token::EndTag(tag));
                        }
                        return;
                    }
                    self.process(Token::EndTag(tag));
                    return;
                }
            }
            Token::Eof => self.process(token),
        }
    }

    /// An HTML tag inside SVG or MathML closes the foreign elements back to
    /// the nearest HTML or integration point, and goes there.
    fn break_out(&mut self, token: Token) {
        while let Some(&node) = self.open.last() {
            let is_html = self
                .element(node)
                .is_some_and(|element| element.namespace == Namespace::Html);
            if is_html
                || self.is_mathml_text_integration_point(node)
                || self.is_html_integration_point(node)
            {
                break;
            }
            self.open.pop();
        }
        self.process(token);
    }
}

/// The HTML start tags that leave SVG and MathML: the formatting and block
/// tags of 13.2.6.5, and `<font>` with a presentational attribute.
fn breaks_out(tag: &Tag) -> bool {
    is_one_of(
        tag,
        &[
            "b",
            "big",
            "blockquote",
            "body",
            "br",
            "center",
            "code",
            "dd",
            "div",
            "dl",
            "dt",
            "em",
            "embed",
            "h1",
            "h2",
            "h3",
            "h4",
            "h5",
            "h6",
            "head",
            "hr",
            "i",
            "img",
            "li",
            "listing",
            "menu",
            "meta",
            "nobr",
            "ol",
            "p",
            "pre",
            "ruby",
            "s",
            "small",
            "span",
            "strong",
            "strike",
            "sub",
            "sup",
            "table",
            "tt",
            "u",
            "ul",
            "var",
        ],
    ) || (tag.name.eq_str("font")
        && tag.attributes.iter().any(|(name, _)| {
            ["color", "face", "size"]
                .iter()
                .any(|presentational| name.eq_str(presentational))
        }))
}

/// The bytes of a value whose code units all fit in one byte; a label of an
/// encoding is ASCII, so a value with other characters names none.
fn latin1(value: &Str) -> Option<Vec<u8>> {
    value.units().map(|unit| u8::try_from(unit).ok()).collect()
}

fn is_one_of(tag: &Tag, names: &[&str]) -> bool {
    names.iter().any(|name| tag.name.eq_str(name))
}

fn is_whitespace(point: u32) -> bool {
    matches!(point, 0x09 | 0x0A | 0x0C | 0x0D | 0x20)
}

fn is_hidden_input(tag: &Tag) -> bool {
    tag.attributes.iter().any(|(name, value)| {
        name.eq_str("type") && value.to_string_lossy().eq_ignore_ascii_case("hidden")
    })
}

fn same_attributes(one: &Tag, other: &Tag) -> bool {
    one.attributes.len() == other.attributes.len()
        && one
            .attributes
            .iter()
            .all(|attribute| other.attributes.contains(attribute))
}

fn html_attributes(tag: &Tag) -> Vec<Attribute> {
    tag.attributes
        .iter()
        .map(|(name, value)| Attribute::new(name.clone(), value.clone()))
        .collect()
}

/// The attributes of a tag in SVG or MathML: their case fixed, and the ones
/// of 13.2.6.1 put in their namespaces.
fn foreign_attributes(tag: &Tag, namespace: Namespace) -> Vec<Attribute> {
    tag.attributes
        .iter()
        .map(|(name, value)| {
            let lossy = name.to_string_lossy();
            let mut attribute = Attribute::new(name.clone(), value.clone());
            if namespace == Namespace::MathMl && lossy == "definitionurl" {
                attribute.local_name = "definitionURL".into();
            }
            if namespace == Namespace::Svg
                && let Some((_, fixed)) = SVG_ATTRIBUTES.iter().find(|(from, _)| *from == lossy)
            {
                attribute.local_name = (*fixed).into();
            }
            if let Some(&(_, prefix, local, space)) =
                FOREIGN_ATTRIBUTES.iter().find(|(from, ..)| *from == lossy)
            {
                attribute.namespace = Some(space);
                attribute.prefix = prefix.map(Str::from);
                attribute.local_name = local.into();
            }
            attribute
        })
        .collect()
}

/// The mode a doctype puts its document in (13.2.6.4.1).
fn quirks_of(doctype: &Doctype) -> QuirksMode {
    let lower = |value: &Option<Str>| {
        value
            .as_ref()
            .map(|value| value.to_string_lossy().to_ascii_lowercase())
    };
    let public = lower(&doctype.public_id);
    let system = lower(&doctype.system_id);
    let starts = |prefixes: &[&str]| {
        public.as_deref().is_some_and(|public| {
            prefixes
                .iter()
                .any(|prefix| public.starts_with(&prefix.to_ascii_lowercase()))
        })
    };
    let no_system = system.as_deref().is_none_or(str::is_empty);
    let quirky = doctype.force_quirks
        || !doctype
            .name
            .as_ref()
            .is_some_and(|name| name.eq_str("html"))
        || public.as_deref().is_some_and(|public| {
            QUIRKY_PUBLIC_IDS
                .iter()
                .any(|id| id.eq_ignore_ascii_case(public))
        })
        || system
            .as_deref()
            .is_some_and(|system| system.eq_ignore_ascii_case(QUIRKY_SYSTEM_ID))
        || starts(&QUIRKY_PUBLIC_PREFIXES)
        || (no_system && starts(&HTML_401_PREFIXES));
    if quirky {
        QuirksMode::Quirks
    } else if starts(&LIMITED_QUIRKY_PREFIXES) || (!no_system && starts(&HTML_401_PREFIXES)) {
        QuirksMode::LimitedQuirks
    } else {
        QuirksMode::NoQuirks
    }
}

fn push_point(units: &mut Vec<u16>, point: u32) {
    match u16::try_from(point) {
        Ok(unit) => units.push(unit),
        Err(_) => {
            let point = point - 0x10000;
            units.push(0xD800 + (point >> 10) as u16);
            units.push(0xDC00 + (point & 0x3FF) as u16);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::format;

    /// The children of `node` written as the web-platform-tests suite writes
    /// a tree, without its "| " margin.
    fn dump(heap: &Heap, node: Gc<Node>, depth: usize, out: &mut Vec<String>) {
        for child in tree::children(heap, node) {
            let indent = "  ".repeat(depth);
            let line = match &heap.get(child).kind {
                NodeKind::Element(element) => {
                    out.push(format!(
                        "{indent}<{}>",
                        element.local_name.to_string_lossy()
                    ));
                    if let Some(contents) = element.template_contents {
                        out.push(format!("{indent}  content"));
                        dump(heap, contents, depth + 2, out);
                    }
                    dump(heap, child, depth + 1, out);
                    continue;
                }
                NodeKind::Text(data) => format!("\"{}\"", data.to_string_lossy()),
                NodeKind::ProcessingInstruction { target, data } => {
                    format!(
                        "<?{} {}?>",
                        target.to_string_lossy(),
                        data.to_string_lossy()
                    )
                }
                NodeKind::DocumentType(doctype) => {
                    format!("<!DOCTYPE {}>", doctype.name.to_string_lossy())
                }
                kind => format!("{kind:?}"),
            };
            out.push(format!("{indent}{line}"));
        }
    }

    fn written(heap: &Heap, node: Gc<Node>) -> Vec<String> {
        let mut out = Vec::new();
        dump(heap, node, 0, &mut out);
        out
    }

    fn units(html: &str) -> Vec<u16> {
        html.encode_utf16().collect()
    }

    fn document(html: &str) -> Vec<String> {
        let mut heap = Heap::new();
        let document = parse_document(&mut heap, &units(html), false);
        written(&heap, document)
    }

    /// Hands `html` to the parser without ending the file, the way a script
    /// sees the document between two of its parts.
    fn feed(parser: &mut Parser, html: &str) {
        parser.tokenizer.push(&units(html));
        while let Some(token) = parser.next_token() {
            parser.step(token);
        }
    }

    /// The encoding a document of `bytes` ends up with, and its last line.
    fn from_bytes(bytes: &[u8], default: Encoding) -> (Encoding, String) {
        let mut heap = Heap::new();
        let document = parse_document_bytes(&mut heap, bytes, false, default);
        let lines = written(&heap, document);
        (
            heap.get(document).encoding(),
            lines.last().unwrap().trim_start().to_string(),
        )
    }

    /// `tail` after a comment longer than the prescan looks.
    fn padded(tail: &[u8]) -> Vec<u8> {
        let mut bytes = b"<!--".to_vec();
        bytes.extend([b'x'; 1100]);
        bytes.extend(b"-->");
        bytes.extend(tail);
        bytes
    }

    #[test]
    fn a_meta_past_the_prescan_parses_the_document_again_in_its_encoding() {
        assert_eq!(
            from_bytes(
                &padded(b"<meta charset=koi8-r><p>\xC1"),
                Encoding::Windows1252
            ),
            (Encoding::Koi8R, "\"\u{430}\"".to_string())
        );
        assert_eq!(
            from_bytes(
                &padded(b"<body><meta http-equiv=CONTENT-TYPE content='text/html; charset=koi8-u'><p>\xC1"),
                Encoding::Windows1252
            ),
            (Encoding::Koi8U, "\"\u{430}\"".to_string())
        );
        assert_eq!(
            from_bytes(
                &padded(b"<meta charset=nonsense http-equiv=content-type content=charset=koi8-r><p>\xC1"),
                Encoding::Windows1252
            ),
            (Encoding::Koi8R, "\"\u{430}\"".to_string())
        );
    }

    #[test]
    fn the_encoding_in_use_once_declared_is_certain() {
        assert_eq!(
            from_bytes(
                &padded(b"<meta charset=windows-1252><meta charset=koi8-r><p>\xC1"),
                Encoding::Windows1252
            ),
            (Encoding::Windows1252, "\"\u{C1}\"".to_string())
        );
        let mut marked = vec![0xEF, 0xBB, 0xBF];
        marked.extend(padded(b"<meta charset=koi8-r><p>\xD0\xB0"));
        assert_eq!(
            from_bytes(&marked, Encoding::Windows1252),
            (Encoding::Utf8, "\"\u{430}\"".to_string())
        );
        let utf16: Vec<u8> = "<?xml?><meta charset=koi8-r><p>\u{430}"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        assert_eq!(
            from_bytes(&utf16, Encoding::Windows1252),
            (Encoding::Utf16Le, "\"\u{430}\"".to_string())
        );
    }

    #[test]
    fn a_meta_may_not_declare_utf_16_or_x_user_defined() {
        assert_eq!(
            from_bytes(
                &padded(b"<meta charset=utf-16><p>\xD0\xB0"),
                Encoding::Windows1252
            ),
            (Encoding::Utf8, "\"\u{430}\"".to_string())
        );
        assert_eq!(
            from_bytes(
                &padded(b"<meta charset=x-user-defined><p>\xC1"),
                Encoding::Windows1251
            ),
            (Encoding::Windows1252, "\"\u{C1}\"".to_string())
        );
    }

    #[test]
    fn a_meta_without_a_usable_declaration_changes_nothing() {
        assert_eq!(
            from_bytes(
                &padded(b"<meta http-equiv=refresh content=charset=koi8-r><meta http-equiv=content-type><meta charset=\x80><meta http-equiv=content-type content=\x80><p>\xC1"),
                Encoding::Windows1252
            ),
            (Encoding::Windows1252, "\"\u{C1}\"".to_string())
        );
    }

    #[test]
    fn a_fragment_inside_a_form_takes_no_form_of_its_own() {
        let mut heap = Heap::new();
        let form = Node::element(&mut heap, Namespace::Html, "form".into(), Vec::new());
        let div = Node::element(&mut heap, Namespace::Html, "div".into(), Vec::new());
        tree::append(&mut heap, form, div);
        let fragment = parse_fragment(
            &mut heap,
            div,
            &units("<form><input>"),
            false,
            QuirksMode::NoQuirks,
        );
        assert_eq!(written(&heap, fragment), ["<input>"]);
    }

    #[test]
    fn noscript_as_the_context_is_raw_text_only_with_scripting() {
        let mut heap = Heap::new();
        let noscript = Node::element(&mut heap, Namespace::Html, "noscript".into(), Vec::new());
        let on = parse_fragment(
            &mut heap,
            noscript,
            &units("<b>x</b>"),
            true,
            QuirksMode::NoQuirks,
        );
        assert_eq!(written(&heap, on), ["\"<b>x</b>\""]);
        let off = parse_fragment(
            &mut heap,
            noscript,
            &units("<b>x</b>"),
            false,
            QuirksMode::NoQuirks,
        );
        assert_eq!(written(&heap, off), ["<b>", "  \"x\""]);
    }

    #[test]
    fn a_select_as_the_context_ignores_a_select_tag() {
        let mut heap = Heap::new();
        let select = Node::element(&mut heap, Namespace::Html, "select".into(), Vec::new());
        let fragment = parse_fragment(
            &mut heap,
            select,
            &units("<select>a"),
            false,
            QuirksMode::NoQuirks,
        );
        assert_eq!(written(&heap, fragment), ["\"a\""]);
    }

    #[test]
    fn text_foster_parented_with_no_table_open_goes_last_into_the_root() {
        let mut heap = Heap::new();
        let tbody = Node::element(&mut heap, Namespace::Html, "tbody".into(), Vec::new());
        let fragment = parse_fragment(
            &mut heap,
            tbody,
            &units("<tr>X"),
            false,
            QuirksMode::NoQuirks,
        );
        assert_eq!(written(&heap, fragment), ["<tr>", "\"X\""]);
    }

    #[test]
    fn foster_parented_text_goes_to_the_element_before_a_table_that_was_taken_out() {
        let mut heap = Heap::new();
        let document = Node::document(&mut heap);
        let mut parser = Parser::new(&mut heap, document, false);
        feed(&mut parser, "<table>");
        let table = parser.current();
        tree::remove(parser.heap, table);
        feed(&mut parser, "x");
        parser.run(&[]);
        assert_eq!(
            written(&heap, document),
            ["<html>", "  <head>", "  <body>", "    \"x\""]
        );
    }

    #[test]
    fn foster_parented_text_before_a_table_moved_into_the_document_is_dropped() {
        let mut heap = Heap::new();
        let document = Node::document(&mut heap);
        let mut parser = Parser::new(&mut heap, document, false);
        feed(&mut parser, "<table>");
        let (html, table) = (parser.open[0], parser.current());
        tree::remove(parser.heap, html);
        tree::append(parser.heap, document, table);
        feed(&mut parser, "x");
        parser.run(&[]);
        assert_eq!(written(&heap, document), ["<table>"]);
    }

    #[test]
    #[should_panic(expected = "a marker has no tag")]
    fn a_marker_has_no_tag() {
        Entry::Marker.tag();
    }

    #[test]
    fn processing_instructions_stay_where_they_are_in_every_mode() {
        assert_eq!(
            document("<!DOCTYPE html><?a b?><p>"),
            [
                "<!DOCTYPE html>",
                "<?a b?>",
                "<html>",
                "  <head>",
                "  <body>",
                "    <p>"
            ]
        );
        assert_eq!(
            document("<table><colgroup><?a b?></table>"),
            [
                "<html>",
                "  <head>",
                "  <body>",
                "    <table>",
                "      <colgroup>",
                "        <?a b?>"
            ]
        );
        assert_eq!(
            document("<frameset><?a b?></frameset><?c d?></html><?e f?>"),
            [
                "<html>",
                "  <head>",
                "  <frameset>",
                "    <?a b?>",
                "  <?c d?>",
                "<?e f?>"
            ]
        );
        assert_eq!(
            document("<p></body></html><?a b?><!--c-->"),
            [
                "<html>",
                "  <head>",
                "  <body>",
                "    <p>",
                "<?a b?>",
                "Comment(\"c\")"
            ]
        );
        assert_eq!(
            document("<svg><?a b?></svg>"),
            [
                "<html>",
                "  <head>",
                "  <body>",
                "    <svg>",
                "      <?a b?>"
            ]
        );
    }

    #[test]
    fn a_template_closed_in_a_cell_brings_the_cell_back() {
        assert_eq!(
            document("<table><tr><td><template></template>x</table>"),
            [
                "<html>",
                "  <head>",
                "  <body>",
                "    <table>",
                "      <tbody>",
                "        <tr>",
                "          <td>",
                "            <template>",
                "              content",
                "            \"x\"",
            ]
        );
    }

    #[test]
    fn a_template_end_tag_after_the_head_with_no_template_is_ignored() {
        assert_eq!(
            document("<head></head></template><p>"),
            ["<html>", "  <head>", "  <body>", "    <p>"]
        );
    }

    #[test]
    fn ruby_text_tags_without_a_ruby_close_nothing() {
        assert_eq!(
            document("<rb>a<rt>b"),
            [
                "<html>",
                "  <head>",
                "  <body>",
                "    <rb>",
                "      \"a\"",
                "      <rt>",
                "        \"b\""
            ]
        );
    }

    #[test]
    fn a_form_end_tag_in_a_template_closes_only_an_open_form() {
        assert_eq!(
            document("<template><p></form>x<form>y</form>z</template>"),
            [
                "<html>",
                "  <head>",
                "    <template>",
                "      content",
                "        <p>",
                "          \"x\"",
                "        <form>",
                "          \"y\"",
                "        \"z\"",
                "  <body>",
            ]
        );
    }

    #[test]
    fn definition_end_tags_close_their_items() {
        assert_eq!(
            document("<dl><dd>a</dd><dt>b</dt>c</dl>"),
            [
                "<html>",
                "  <head>",
                "  <body>",
                "    <dl>",
                "      <dd>",
                "        \"a\"",
                "      <dt>",
                "        \"b\"",
                "      \"c\"",
            ]
        );
    }

    #[test]
    fn an_end_tag_in_svg_stops_at_a_template() {
        assert_eq!(
            document("<template><svg></div>x</template>y"),
            [
                "<html>",
                "  <head>",
                "    <template>",
                "      content",
                "        <svg>",
                "          \"x\"",
                "  <body>",
                "    \"y\"",
            ]
        );
    }
}
