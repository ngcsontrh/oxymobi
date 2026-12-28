//! Simplified XML writer matching libmobi's built-in `xmlwriter.c` byte-for-byte.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum XmlMode {
    Name,
    Attr,
    Text,
}

#[derive(Debug, Clone)]
struct XmlState {
    name: String,
    mode: XmlMode,
}

/// Streaming indented XML writer reproducing `libmobi/src/xmlwriter.c` exact output.
#[derive(Debug)]
pub struct XmlWriter {
    buf: Vec<u8>,
    states: Vec<XmlState>,
    pending_ns: Option<(String, String)>,
    indent_enable: bool,
    indent_next: bool,
}

impl Default for XmlWriter {
    fn default() -> Self {
        Self::new()
    }
}

impl XmlWriter {
    pub fn new() -> Self {
        Self {
            buf: Vec::with_capacity(4096),
            states: Vec::new(),
            pending_ns: None,
            indent_enable: false,
            indent_next: false,
        }
    }

    pub fn set_indent(&mut self, indent: bool) {
        self.indent_enable = indent;
        self.indent_next = true;
    }

    fn write_indent(&mut self) {
        let level = self.states.len();
        let spaces = level.saturating_sub(1);
        for _ in 0..spaces {
            self.buf.push(b' ');
        }
    }

    fn write_encoded(&mut self, s: &str) {
        for &c in s.as_bytes() {
            match c {
                b'<' => self.buf.extend_from_slice(b"&lt;"),
                b'>' => self.buf.extend_from_slice(b"&gt;"),
                b'&' => self.buf.extend_from_slice(b"&amp;"),
                b'"' => self.buf.extend_from_slice(b"&quot;"),
                b'\r' => self.buf.extend_from_slice(b"&#13;"),
                _ => self.buf.push(c),
            }
        }
    }

    fn write_encoded_attr(&mut self, s: &str) {
        for &c in s.as_bytes() {
            match c {
                b'<' => self.buf.extend_from_slice(b"&lt;"),
                b'>' => self.buf.extend_from_slice(b"&gt;"),
                b'&' => self.buf.extend_from_slice(b"&amp;"),
                b'"' => self.buf.extend_from_slice(b"&quot;"),
                b'\r' => self.buf.extend_from_slice(b"&#13;"),
                b'\n' => self.buf.extend_from_slice(b"&#10;"),
                b'\t' => self.buf.extend_from_slice(b"&#9;"),
                _ => self.buf.push(c),
            }
        }
    }

    fn save_ns(&mut self, name: String, value: String) {
        if self.pending_ns.is_none() {
            self.pending_ns = Some((name, value));
        }
    }

    fn flush_ns(&mut self) {
        if let Some((name, value)) = self.pending_ns.take() {
            self.write_attribute(&name, &value);
        }
    }

    pub fn start_document(&mut self) {
        self.buf.extend_from_slice(b"<?xml version=\"1.0\"?>\n");
    }

    pub fn end_document(&mut self) {
        while !self.states.is_empty() {
            self.end_element();
        }
        if !self.indent_enable {
            self.buf.push(b'\n');
        }
    }

    pub fn start_element(&mut self, name: &str) {
        if let Some(state) = self.states.last_mut() {
            match state.mode {
                XmlMode::Attr => {
                    self.end_attribute();
                    self.flush_ns();
                    self.buf.push(b'>');
                    if self.indent_enable {
                        self.buf.push(b'\n');
                    }
                    if let Some(s) = self.states.last_mut() {
                        s.mode = XmlMode::Text;
                    }
                }
                XmlMode::Name => {
                    self.flush_ns();
                    self.buf.push(b'>');
                    if self.indent_enable {
                        self.buf.push(b'\n');
                    }
                    if let Some(s) = self.states.last_mut() {
                        s.mode = XmlMode::Text;
                    }
                }
                XmlMode::Text => {}
            }
        }
        self.states.push(XmlState {
            name: name.to_string(),
            mode: XmlMode::Name,
        });
        if self.indent_enable {
            self.write_indent();
        }
        self.buf.push(b'<');
        self.buf.extend_from_slice(name.as_bytes());
    }

    pub fn start_element_ns(
        &mut self,
        prefix: Option<&str>,
        name: &str,
        namespace_uri: Option<&str>,
    ) {
        match prefix {
            Some(p) => {
                let prefixed = format!("{p}:{name}");
                self.start_element(&prefixed);
            }
            None => {
                self.start_element(name);
            }
        }
        if let Some(uri) = namespace_uri {
            let ns_attr = match prefix {
                Some(p) => format!("xmlns:{p}"),
                None => "xmlns".to_string(),
            };
            self.save_ns(ns_attr, uri.to_string());
        }
    }

    pub fn end_element(&mut self) {
        let Some(state) = self.states.last().cloned() else {
            return;
        };
        match state.mode {
            XmlMode::Attr => {
                self.end_attribute();
                // Match xmlwriter.c quirky behavior (never hit in normal OPF/NCX calls)
                self.flush_ns();
                if self.indent_enable {
                    self.indent_next = true;
                }
                self.buf.extend_from_slice(b"/>");
            }
            XmlMode::Name => {
                self.flush_ns();
                if self.indent_enable {
                    self.indent_next = true;
                }
                self.buf.extend_from_slice(b"/>");
            }
            XmlMode::Text => {
                if self.indent_enable && self.indent_next {
                    self.write_indent();
                }
                self.indent_next = true;
                self.buf.extend_from_slice(b"</");
                self.buf.extend_from_slice(state.name.as_bytes());
                self.buf.push(b'>');
            }
        }
        if self.indent_enable {
            self.buf.push(b'\n');
        }
        self.states.pop();
    }

    pub fn start_attribute(&mut self, name: &str) {
        if let Some(mode) = self.states.last().map(|s| s.mode) {
            if mode == XmlMode::Attr {
                self.end_attribute();
            }
            if matches!(mode, XmlMode::Attr | XmlMode::Name) {
                self.buf.push(b' ');
                self.buf.extend_from_slice(name.as_bytes());
                self.buf.extend_from_slice(b"=\"");
                if let Some(s) = self.states.last_mut() {
                    s.mode = XmlMode::Attr;
                }
            }
        }
    }

    pub fn end_attribute(&mut self) {
        if let Some(s) = self.states.last_mut()
            && s.mode == XmlMode::Attr
        {
            s.mode = XmlMode::Name;
            self.buf.push(b'"');
        }
    }

    pub fn write_attribute(&mut self, name: &str, content: &str) {
        self.start_attribute(name);
        self.write_string(content);
        self.end_attribute();
    }

    pub fn write_attribute_ns(
        &mut self,
        prefix: Option<&str>,
        name: &str,
        namespace_uri: Option<&str>,
        content: &str,
    ) {
        if let Some(uri) = namespace_uri {
            let ns_attr = match prefix {
                Some(p) => format!("xmlns:{p}"),
                None => "xmlns".to_string(),
            };
            self.save_ns(ns_attr, uri.to_string());
        }
        match prefix {
            Some(p) => {
                let prefixed = format!("{p}:{name}");
                self.write_attribute(&prefixed, content);
            }
            None => self.write_attribute(name, content),
        }
    }

    pub fn write_element_ns(
        &mut self,
        prefix: Option<&str>,
        name: &str,
        namespace_uri: Option<&str>,
        content: &str,
    ) {
        self.start_element_ns(prefix, name, namespace_uri);
        self.write_string(content);
        self.end_element();
    }

    pub fn write_string(&mut self, content: &str) {
        let mode = self.states.last().map(|s| s.mode);
        match mode {
            Some(XmlMode::Name) => {
                self.flush_ns();
                self.buf.push(b'>');
                if let Some(s) = self.states.last_mut() {
                    s.mode = XmlMode::Text;
                }
                self.write_encoded(content);
                if self.indent_enable {
                    self.indent_next = false;
                }
            }
            Some(XmlMode::Text) => {
                self.write_encoded(content);
                if self.indent_enable {
                    self.indent_next = false;
                }
            }
            Some(XmlMode::Attr) => {
                self.write_encoded_attr(content);
            }
            None => {
                self.buf.extend_from_slice(content.as_bytes());
                if self.indent_enable {
                    self.indent_next = false;
                }
            }
        }
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.buf
    }
}
