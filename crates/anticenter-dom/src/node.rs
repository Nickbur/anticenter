//! What a node is: its kind, its data and its links to the others.

use alloc::vec::Vec;
use anticenter_encoding::Encoding;
use anticenter_gc::{Gc, Heap, Trace, Tracer};
use anticenter_string::Str;

/// The namespaces the HTML parser puts elements and attributes in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Namespace {
    Html,
    Svg,
    MathMl,
    XLink,
    Xml,
    XmlNs,
}

/// How a document lays out: chosen by the HTML parser from its doctype.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum QuirksMode {
    #[default]
    NoQuirks,
    Quirks,
    LimitedQuirks,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attribute {
    /// `None` for an attribute of no namespace, which most are.
    pub namespace: Option<Namespace>,
    /// `xlink` of `xlink:href`.
    pub prefix: Option<Str>,
    pub local_name: Str,
    pub value: Str,
}

impl Attribute {
    /// An attribute of no namespace, as HTML writes most of them.
    pub fn new(local_name: Str, value: Str) -> Attribute {
        Attribute {
            namespace: None,
            prefix: None,
            local_name,
            value,
        }
    }
}

#[derive(Debug)]
pub struct Element {
    pub namespace: Namespace,
    pub local_name: Str,
    pub attributes: Vec<Attribute>,
    /// The contents of an HTML `template`: a fragment of its own, which is not
    /// among the element's children.
    pub template_contents: Option<Gc<Node>>,
}

impl Element {
    pub fn is(&self, namespace: Namespace, local_name: &str) -> bool {
        self.namespace == namespace && self.local_name.eq_str(local_name)
    }

    /// The value of the attribute of no namespace named `local_name`.
    pub fn attribute(&self, local_name: &str) -> Option<&Str> {
        self.attributes
            .iter()
            .find(|attribute| {
                attribute.namespace.is_none() && attribute.local_name.eq_str(local_name)
            })
            .map(|attribute| &attribute.value)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct DocumentType {
    pub name: Str,
    pub public_id: Str,
    pub system_id: Str,
}

#[derive(Debug)]
pub enum NodeKind {
    /// A document, with its mode and the encoding its bytes were decoded
    /// with (`document.characterSet`).
    Document {
        quirks: QuirksMode,
        encoding: Encoding,
    },
    DocumentType(DocumentType),
    DocumentFragment,
    Element(Element),
    Text(Str),
    Comment(Str),
    /// `<?target data?>`, which HTML parses since September 2026.
    ProcessingInstruction {
        target: Str,
        data: Str,
    },
}

/// A node of a tree. The links are kept by the functions of `tree`.
#[derive(Debug)]
pub struct Node {
    pub kind: NodeKind,
    pub(crate) parent: Option<Gc<Node>>,
    pub(crate) first_child: Option<Gc<Node>>,
    pub(crate) last_child: Option<Gc<Node>>,
    pub(crate) previous_sibling: Option<Gc<Node>>,
    pub(crate) next_sibling: Option<Gc<Node>>,
}

impl Node {
    fn new(heap: &mut Heap, kind: NodeKind) -> Gc<Node> {
        heap.alloc(Node {
            kind,
            parent: None,
            first_child: None,
            last_child: None,
            previous_sibling: None,
            next_sibling: None,
        })
    }

    pub fn document(heap: &mut Heap) -> Gc<Node> {
        Node::new(
            heap,
            NodeKind::Document {
                quirks: QuirksMode::NoQuirks,
                encoding: Encoding::Utf8,
            },
        )
    }

    pub fn doctype(heap: &mut Heap, doctype: DocumentType) -> Gc<Node> {
        Node::new(heap, NodeKind::DocumentType(doctype))
    }

    pub fn fragment(heap: &mut Heap) -> Gc<Node> {
        Node::new(heap, NodeKind::DocumentFragment)
    }

    /// An element; an HTML `template` comes with its contents fragment.
    pub fn element(
        heap: &mut Heap,
        namespace: Namespace,
        local_name: Str,
        attributes: Vec<Attribute>,
    ) -> Gc<Node> {
        let template_contents = (namespace == Namespace::Html && local_name.eq_str("template"))
            .then(|| Node::fragment(heap));
        Node::new(
            heap,
            NodeKind::Element(Element {
                namespace,
                local_name,
                attributes,
                template_contents,
            }),
        )
    }

    pub fn text(heap: &mut Heap, data: Str) -> Gc<Node> {
        Node::new(heap, NodeKind::Text(data))
    }

    pub fn comment(heap: &mut Heap, data: Str) -> Gc<Node> {
        Node::new(heap, NodeKind::Comment(data))
    }

    pub fn processing_instruction(heap: &mut Heap, target: Str, data: Str) -> Gc<Node> {
        Node::new(heap, NodeKind::ProcessingInstruction { target, data })
    }

    pub fn parent(&self) -> Option<Gc<Node>> {
        self.parent
    }

    pub fn first_child(&self) -> Option<Gc<Node>> {
        self.first_child
    }

    pub fn last_child(&self) -> Option<Gc<Node>> {
        self.last_child
    }

    pub fn previous_sibling(&self) -> Option<Gc<Node>> {
        self.previous_sibling
    }

    pub fn next_sibling(&self) -> Option<Gc<Node>> {
        self.next_sibling
    }

    pub fn as_element(&self) -> Option<&Element> {
        match &self.kind {
            NodeKind::Element(element) => Some(element),
            _ => None,
        }
    }

    pub fn as_element_mut(&mut self) -> Option<&mut Element> {
        match &mut self.kind {
            NodeKind::Element(element) => Some(element),
            _ => None,
        }
    }

    /// The mode of a document. Only a document has one.
    pub fn quirks(&self) -> QuirksMode {
        match self.kind {
            NodeKind::Document { quirks, .. } => quirks,
            _ => panic!("only a document has a mode, not {:?}", self.kind),
        }
    }

    /// Sets the mode of a document, as its doctype decides it.
    pub fn set_quirks(&mut self, mode: QuirksMode) {
        match &mut self.kind {
            NodeKind::Document { quirks, .. } => *quirks = mode,
            kind => panic!("only a document has a mode, not {kind:?}"),
        }
    }

    /// The encoding of a document: UTF-8 unless its bytes were decoded with
    /// another. Only a document has one.
    pub fn encoding(&self) -> Encoding {
        match self.kind {
            NodeKind::Document { encoding, .. } => encoding,
            _ => panic!("only a document has an encoding, not {:?}", self.kind),
        }
    }

    pub fn set_encoding(&mut self, encoding: Encoding) {
        match &mut self.kind {
            NodeKind::Document { encoding: old, .. } => *old = encoding,
            kind => panic!("only a document has an encoding, not {kind:?}"),
        }
    }

    /// The data of a text node. A string does not change, so the parser puts
    /// the text that grew in its place.
    pub fn as_text_mut(&mut self) -> Option<&mut Str> {
        match &mut self.kind {
            NodeKind::Text(data) => Some(data),
            _ => None,
        }
    }
}

impl Trace for Node {
    fn trace(&self, tracer: &mut Tracer<'_>) {
        self.parent.trace(tracer);
        self.first_child.trace(tracer);
        self.last_child.trace(tracer);
        self.previous_sibling.trace(tracer);
        self.next_sibling.trace(tracer);
        if let NodeKind::Element(element) = &self.kind {
            element.template_contents.trace(tracer);
        }
    }
}
