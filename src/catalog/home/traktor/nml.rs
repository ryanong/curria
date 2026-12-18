//! A lossless element tree for parts of an NML file. Each element keeps the
//! bytes it was read from, so writing an unedited element reproduces them
//! exactly; only elements whose attributes changed are formatted anew.

use anyhow::{Context, Result, bail};
use quick_xml::XmlVersion;
use quick_xml::events::{BytesStart, Event};
use quick_xml::reader::Reader;

#[derive(Debug, Clone)]
pub enum Content {
    Element(Element),
    /// Text, whitespace or anything else between elements, as read.
    Raw(Vec<u8>),
}

#[derive(Debug, Clone)]
pub struct Element {
    pub name: String,
    attributes: Vec<(String, String)>,
    pub children: Vec<Content>,
    /// The start tag as read; `None` once attributes change or when new.
    start_tag: Option<Vec<u8>>,
    /// The end tag as read; `None` for `<X/>`.
    end_tag: Option<Vec<u8>>,
}

impl Element {
    pub fn new(name: &str, attributes: &[(&str, &str)]) -> Self {
        Self {
            name: name.to_string(),
            attributes: attributes
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            children: Vec::new(),
            start_tag: None,
            end_tag: Some(format!("</{name}>").into_bytes()),
        }
    }

    pub fn attribute(&self, key: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    pub fn set_attribute(&mut self, key: &str, value: &str) {
        match self.attributes.iter_mut().find(|(k, _)| k == key) {
            Some((_, existing)) => *existing = value.to_string(),
            None => self.attributes.push((key.to_string(), value.to_string())),
        }
        self.start_tag = None;
    }

    pub fn elements(&self) -> impl Iterator<Item = &Element> {
        self.children.iter().filter_map(|c| match c {
            Content::Element(e) => Some(e),
            Content::Raw(_) => None,
        })
    }

    pub fn elements_mut(&mut self) -> impl Iterator<Item = &mut Element> {
        self.children.iter_mut().filter_map(|c| match c {
            Content::Element(e) => Some(e),
            Content::Raw(_) => None,
        })
    }

    pub fn child(&self, name: &str) -> Option<&Element> {
        self.elements().find(|e| e.name == name)
    }

    pub fn child_mut(&mut self, name: &str) -> Option<&mut Element> {
        self.elements_mut().find(|e| e.name == name)
    }

    /// Append `element` on its own line, as Traktor lays out its file.
    pub fn push(&mut self, element: Element) {
        if self.end_tag.is_none() {
            self.end_tag = Some(format!("</{}>", self.name).into_bytes());
            self.start_tag = None;
        }
        self.children.push(Content::Element(element));
        self.children.push(Content::Raw(b"\n".to_vec()));
    }

    pub fn write_to(&self, out: &mut Vec<u8>) {
        match &self.start_tag {
            Some(raw) => out.extend_from_slice(raw),
            None => self.write_start_tag(out),
        }
        for child in &self.children {
            match child {
                Content::Element(e) => e.write_to(out),
                Content::Raw(raw) => out.extend_from_slice(raw),
            }
        }
        if let Some(end) = &self.end_tag {
            out.extend_from_slice(end);
        }
    }

    fn write_start_tag(&self, out: &mut Vec<u8>) {
        out.push(b'<');
        out.extend_from_slice(self.name.as_bytes());
        for (key, value) in &self.attributes {
            let value = quick_xml::escape::escape(value.as_str());
            out.extend_from_slice(format!(" {key}=\"{value}\"").as_bytes());
        }
        out.extend_from_slice(if self.end_tag.is_some() { b">" } else { b"/>" });
    }
}

/// The first element named `name` in `src`, and the byte range it spans.
pub fn find_element(src: &[u8], name: &str) -> Result<Option<(std::ops::Range<usize>, Element)>> {
    let mut reader = Reader::from_reader(src);
    loop {
        let begin = position(&reader);
        match reader.read_event()? {
            Event::Start(start) if start.name().as_ref() == name => {
                let element = read_element(&mut reader, src, begin, &start, false)?;
                return Ok(Some((begin..position(&reader), element)));
            }
            Event::Empty(start) if start.name().as_ref() == name => {
                let element = read_element(&mut reader, src, begin, &start, true)?;
                return Ok(Some((begin..position(&reader), element)));
            }
            Event::Eof => return Ok(None),
            _ => {}
        }
    }
}

/// An attribute of the document's root element, read without reading on.
pub fn root_attribute(src: impl std::io::BufRead, key: &str) -> Result<Option<String>> {
    let mut reader = Reader::from_reader(src);
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf)? {
            Event::Start(start) | Event::Empty(start) => {
                return Ok(attributes(&start)?
                    .into_iter()
                    .find(|(k, _)| k == key)
                    .map(|(_, v)| v));
            }
            Event::Eof => bail!("The file has no root element"),
            _ => buf.clear(),
        }
    }
}

fn read_element(
    reader: &mut Reader<&[u8]>,
    src: &[u8],
    begin: usize,
    start: &BytesStart,
    empty: bool,
) -> Result<Element> {
    let mut element = Element {
        name: start.name().as_ref().to_string(),
        attributes: attributes(start)?,
        children: Vec::new(),
        start_tag: Some(src[begin..position(reader)].to_vec()),
        end_tag: None,
    };
    if empty {
        return Ok(element);
    }
    loop {
        let child_begin = position(reader);
        match reader.read_event()? {
            Event::Start(child) => {
                let child = read_element(reader, src, child_begin, &child, false)?;
                element.children.push(Content::Element(child));
            }
            Event::Empty(child) => {
                let child = read_element(reader, src, child_begin, &child, true)?;
                element.children.push(Content::Element(child));
            }
            Event::End(_) => {
                element.end_tag = Some(src[child_begin..position(reader)].to_vec());
                return Ok(element);
            }
            Event::Eof => bail!("<{}> is not closed", element.name),
            _ => element
                .children
                .push(Content::Raw(src[child_begin..position(reader)].to_vec())),
        }
    }
}

fn attributes(start: &BytesStart) -> Result<Vec<(String, String)>> {
    start
        .attributes()
        .map(|attribute| {
            let attribute = attribute?;
            let key = attribute.key.as_ref().to_string();
            let value = attribute
                .normalized_value(XmlVersion::Implicit1_0)
                .with_context(|| format!("Bad value for attribute {key}"))?;
            Ok((key, value.into_owned()))
        })
        .collect()
}

fn position(reader: &Reader<&[u8]>) -> usize {
    reader.buffer_position() as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &[u8] = b"<A X=\"1\"><B  Y='a &amp; b'/>\n<C></C>text &amp; more</A>";

    fn parsed() -> Element {
        find_element(DOC, "A").unwrap().unwrap().1
    }

    #[test]
    fn an_unedited_element_writes_back_byte_for_byte() {
        let mut out = Vec::new();

        parsed().write_to(&mut out);

        assert_eq!(out, DOC);
    }

    #[test]
    fn attribute_values_are_unescaped() {
        assert_eq!(parsed().child("B").unwrap().attribute("Y"), Some("a & b"));
    }

    #[test]
    fn an_edited_attribute_is_escaped_and_the_rest_kept() {
        let mut element = parsed();
        element.child_mut("C").unwrap().set_attribute("N", "<x>");
        let mut out = Vec::new();

        element.write_to(&mut out);

        assert_eq!(
            String::from_utf8(out).unwrap(),
            "<A X=\"1\"><B  Y='a &amp; b'/>\n<C N=\"&lt;x&gt;\"></C>text &amp; more</A>"
        );
    }
}
