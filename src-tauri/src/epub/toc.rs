//! Chapter boundaries from EPUB 3 navigation documents and EPUB 2 NCX files.

use std::{
    collections::{BTreeMap, HashMap},
    io::{Cursor, Read},
};

use roxmltree::{Document, Node, ParsingOptions};
use serde::Serialize;
use zip::ZipArchive;

const MAX_MEMBER_BYTES: u64 = 16 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 128 * 1024 * 1024;
pub const ARCHIVE_URL: &str = "https://epub.invalid/";

struct Archive {
    zip: ZipArchive<Cursor<Vec<u8>>>,
    remaining: u64,
}

impl Archive {
    fn open(bytes: Vec<u8>) -> Option<Self> {
        Some(Self {
            zip: ZipArchive::new(Cursor::new(bytes)).ok()?,
            remaining: MAX_TOTAL_BYTES,
        })
    }

    fn read(&mut self, path: &str) -> Option<Vec<u8>> {
        let entry = self.zip.by_name(path).ok()?;
        let limit = self.remaining.min(MAX_MEMBER_BYTES);
        if entry.size() > limit {
            return None;
        }
        let mut bytes = Vec::new();
        entry.take(limit + 1).read_to_end(&mut bytes).ok()?;
        let size = bytes.len() as u64;
        if size > limit {
            return None;
        }
        self.remaining -= size;
        Some(bytes)
    }

    fn text(&mut self, path: &str) -> Option<String> {
        let bytes = self.read(path)?;
        String::from_utf8(bytes).ok()
    }
}

struct Resource<'a> {
    path: String,
    media_type: &'a str,
    properties: &'a str,
}

struct Target {
    anchor: String,
    entry: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Position {
    file: usize,
    offset: usize,
}

struct TocEntry {
    title: String,
    subtree_end: usize,
    start: Option<Position>,
    span: Option<(Position, Position)>,
}

struct ContentFile {
    path: String,
    html: String,
}

pub struct TocBook {
    pub title: String,
    pub authors: Vec<String>,
    pub text_characters: u32,
    pub cover_path: Option<String>,
    toc: Vec<TocEntry>,
    files: Vec<ContentFile>,
    archive: Archive,
}

#[derive(Serialize)]
struct DirectoryEntry<'a> {
    id: usize,
    title: &'a str,
}

pub struct Section {
    pub title: String,
    pub parts: Vec<Part>,
}

pub struct Part {
    pub path: String,
    pub html: String,
}

impl TocBook {
    pub fn read_image(&mut self, path: &str) -> Option<Vec<u8>> {
        self.archive.read(path).filter(|bytes| !bytes.is_empty())
    }

    pub fn directory(&self) -> serde_json::Value {
        let toc: Vec<_> = self
            .toc
            .iter()
            .enumerate()
            .filter(|(_, entry)| entry.span.is_some() && !entry.title.is_empty())
            .map(|(id, entry)| DirectoryEntry {
                id,
                title: &entry.title,
            })
            .collect();
        serde_json::json!({
            "text_characters": self.text_characters,
            "toc": toc,
        })
    }

    pub fn sections(
        &self,
        plan: Option<&super::analysis::ImportPlan>,
    ) -> Option<(Vec<Section>, bool)> {
        if let Some(plan) = plan
            && let Some(ranges) = self.planned_ranges(plan)
            && let Some(sections) = self.slice_sections(ranges)
            && sections.iter().any(|section| !section.parts.is_empty())
        {
            return Some((sections, true));
        }

        // Keep the original navigation import available when Gemini is unavailable.
        let mut starts = BTreeMap::new();
        for (id, entry) in self.toc.iter().enumerate() {
            if let Some(start) = entry.start
                && !entry.title.is_empty()
            {
                starts
                    .entry(start)
                    .and_modify(|previous: &mut usize| {
                        if id < self.toc[*previous].subtree_end {
                            *previous = id;
                        }
                    })
                    .or_insert(id);
            }
        }
        let mut starts = starts.into_iter().peekable();
        let end = Position {
            file: self.files.len(),
            offset: 0,
        };
        let mut ranges = Vec::new();
        while let Some((start, id)) = starts.next() {
            let stop = starts.peek().map_or(end, |&(position, _)| position);
            ranges.push((start, stop, self.toc[id].title.as_str()));
        }
        self.slice_sections(ranges)
            .map(|sections| (sections, false))
    }

    fn planned_ranges(
        &self,
        plan: &super::analysis::ImportPlan,
    ) -> Option<Vec<(Position, Position, &str)>> {
        let mut ranges = Vec::new();
        let mut previous_subtree_end = 0;
        let mut previous_stop = None;
        for &id in &plan.chapter_ids {
            let entry = self.toc.get(id)?;
            let (start, stop) = entry.span?;
            if id < previous_subtree_end
                || entry.title.is_empty()
                || previous_stop.is_some_and(|end| end > start)
            {
                return None;
            }
            ranges.push((start, stop, entry.title.as_str()));
            previous_subtree_end = entry.subtree_end;
            previous_stop = Some(stop);
        }
        Some(ranges)
    }

    fn slice_sections(&self, ranges: Vec<(Position, Position, &str)>) -> Option<Vec<Section>> {
        if ranges.is_empty() {
            return None;
        }
        let mut sections = Vec::new();
        let mut slices = vec![Vec::new(); self.files.len()];
        for (chapter, (start, stop, title)) in ranges.into_iter().enumerate() {
            sections.push(Section {
                title: title.to_owned(),
                parts: Vec::new(),
            });
            add_slices(&mut slices, chapter, start, stop);
        }
        for (file, slices) in self.files.iter().zip(slices) {
            if slices.is_empty() {
                continue;
            }
            for (chapter, html) in slice_html(&file.html, &slices)? {
                sections[chapter].parts.push(Part {
                    path: file.path.clone(),
                    html,
                });
            }
        }
        Some(sections)
    }
}

fn add_slices(
    slices: &mut [Vec<(usize, usize, usize)>],
    chapter: usize,
    start: Position,
    stop: Position,
) {
    let last = if stop.offset == 0 {
        stop.file
    } else {
        stop.file + 1
    };
    for (file, slices) in slices.iter_mut().enumerate().take(last).skip(start.file) {
        let from = if file == start.file { start.offset } else { 0 };
        let to = if file == stop.file {
            stop.offset
        } else {
            usize::MAX
        };
        slices.push((chapter, from, to));
    }
}

pub fn read(bytes: Vec<u8>) -> Option<TocBook> {
    let mut archive = Archive::open(bytes)?;
    let container = archive.text("META-INF/container.xml")?;
    let container = parse_xml(&container)?;
    let rootfile = container
        .descendants()
        .find(|node| node.has_tag_name("rootfile"))?;
    let (package_path, _) = resolve("", rootfile.attribute("full-path")?)?;
    let package = archive.text(&package_path)?;
    let package = parse_xml(&package)?;
    let root = package.root_element();
    let manifest: HashMap<_, _> = child(root, "manifest")?
        .children()
        .filter(|node| node.has_tag_name("item"))
        .filter_map(|node| {
            Some((
                node.attribute("id")?,
                Resource {
                    path: resolve(&package_path, node.attribute("href")?)?.0,
                    media_type: node.attribute("media-type").unwrap_or_default(),
                    properties: node.attribute("properties").unwrap_or_default(),
                },
            ))
        })
        .collect();
    let spine = child(root, "spine")?;
    let files: Vec<_> = spine
        .children()
        .filter(|node| node.has_tag_name("itemref") && node.attribute("linear") != Some("no"))
        .filter_map(|node| manifest.get(node.attribute("idref")?))
        .filter(|item| matches!(item.media_type, "application/xhtml+xml" | "text/html"))
        .filter(|item| !is_nav(item))
        .map(|item| item.path.as_str())
        .collect();

    let (navigation, ncx) = match manifest.values().find(|item| is_nav(item)) {
        Some(item) => (item, false),
        None => (manifest.get(spine.attribute("toc")?)?, true),
    };
    let (mut toc, mut targets) = read_targets(&mut archive, &navigation.path, ncx, &files)?;
    let mut content = Vec::new();
    let mut text_characters = 0;
    let front_matter_files: Vec<_> = child(root, "guide")
        .into_iter()
        .flat_map(|guide| guide.children())
        .filter(|reference| matches!(reference.attribute("type"), Some("cover" | "toc")))
        .filter_map(|reference| {
            resolve(&package_path, reference.attribute("href")?).map(|item| item.0)
        })
        .collect();

    for path in files {
        let html = unwrap_svg_images(archive.text(path)?);
        let points = targets.remove(path).unwrap_or_default();
        let characters = index_html(&html, &points, content.len(), &mut toc);
        if !front_matter_files.iter().any(|entry| entry == path) {
            text_characters += characters;
        }
        content.push(ContentFile {
            path: path.to_owned(),
            html,
        });
    }
    if toc.iter().all(|entry| entry.start.is_none()) {
        return None;
    }
    index_toc_spans(
        &mut toc,
        Position {
            file: content.len(),
            offset: 0,
        },
    );

    let metadata = child(root, "metadata");
    let cover_path = find_cover_path(&manifest, metadata);
    let title = metadata
        .and_then(|node| child(node, "title"))
        .map_or_else(String::new, text);
    let authors = metadata
        .into_iter()
        .flat_map(|node| node.children())
        .filter(|node| node.has_tag_name("creator"))
        .map(text)
        .filter(|name| !name.is_empty())
        .collect();
    Some(TocBook {
        title,
        authors,
        text_characters: text_characters as u32,
        cover_path,
        toc,
        files: content,
        archive,
    })
}

fn find_cover_path(manifest: &HashMap<&str, Resource<'_>>, metadata: Option<Node<'_, '_>>) -> Option<String> {
    // 1. EPUB 3 cover-image property
    if let Some(item) = manifest.values().find(|item| {
        item.media_type.starts_with("image/")
            && item
                .properties
                .split_whitespace()
                .any(|prop| prop == "cover-image")
    }) {
        return Some(item.path.clone());
    }

    // 2. EPUB 2 <meta name="cover" content="..."/>
    if let Some(meta_content) = metadata.and_then(|node| {
        node.children()
            .filter(|child| child.has_tag_name("meta"))
            .find(|child| child.attribute("name").is_some_and(|name| name.eq_ignore_ascii_case("cover")))
            .and_then(|child| child.attribute("content"))
            .map(str::trim)
            .filter(|value| !value.is_empty())
    }) {
        if let Some(item) = manifest
            .get(meta_content)
            .filter(|item| item.media_type.starts_with("image/"))
        {
            return Some(item.path.clone());
        }
        if let Some(item) = manifest.values().find(|item| {
            item.media_type.starts_with("image/")
                && (item.path == meta_content || item.path.ends_with(&format!("/{meta_content}")))
        }) {
            return Some(item.path.clone());
        }
    }

    // 3. Fallback: manifest item with id "cover" or "cover-image"
    manifest
        .iter()
        .find(|(id, item)| {
            item.media_type.starts_with("image/")
                && (id.eq_ignore_ascii_case("cover") || id.eq_ignore_ascii_case("cover-image"))
        })
        .map(|(_, item)| item.path.clone())
}

fn unwrap_svg_images(mut html: String) -> String {
    if !html.contains("<svg") {
        return html;
    }
    let Some(document) = parse_xml(&html) else {
        return html;
    };
    // EPUB cover pages often wrap a single JPEG in SVG for sizing.
    let replacements: Vec<_> = document
        .descendants()
        .filter(|node| node.has_tag_name(("http://www.w3.org/2000/svg", "svg")))
        .filter_map(|svg| {
            let mut children = svg.children().filter(Node::is_element);
            let image = children.find(|node| !node.has_tag_name("title"))?;
            if !image.has_tag_name("image") || children.any(|node| !node.has_tag_name("title")) {
                return None;
            }
            let src = image
                .attribute("href")
                .or_else(|| image.attribute(("http://www.w3.org/1999/xlink", "href")))?;
            let alt = child(svg, "title").map_or_else(String::new, text);
            let escape = |value: &str| {
                value
                    .replace('&', "&amp;")
                    .replace('"', "&quot;")
                    .replace('<', "&lt;")
            };
            Some((
                svg.range(),
                format!(r#"<img src="{}" alt="{}"/>"#, escape(src), escape(&alt)),
            ))
        })
        .collect();
    for (range, image) in replacements.into_iter().rev() {
        html.replace_range(range, &image);
    }
    html
}

fn parse_xml(source: &str) -> Option<Document<'_>> {
    Document::parse_with_options(
        source,
        ParsingOptions {
            allow_dtd: true,
            ..Default::default()
        },
    )
    .ok()
}

fn child<'a, 'input>(node: Node<'a, 'input>, name: &str) -> Option<Node<'a, 'input>> {
    node.children().find(|child| child.has_tag_name(name))
}

fn text(node: Node<'_, '_>) -> String {
    node.descendants()
        .filter(Node::is_text)
        .filter_map(|node| node.text())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn is_nav(item: &Resource<'_>) -> bool {
    item.properties
        .split_whitespace()
        .any(|property| property == "nav")
}

type Targets = HashMap<String, Vec<Target>>;

fn read_targets(
    archive: &mut Archive,
    path: &str,
    ncx: bool,
    files: &[&str],
) -> Option<(Vec<TocEntry>, Targets)> {
    let source = archive.text(path)?;
    let document = parse_xml(&source)?;
    let nav = if ncx {
        document
            .descendants()
            .find(|node| node.has_tag_name("navMap"))?
    } else {
        let nav = document.descendants().find(|node| {
            node.has_tag_name("nav")
                && node
                    .attribute(("http://www.idpf.org/2007/ops", "type"))
                    .is_some_and(|kind| kind.split_whitespace().any(|token| token == "toc"))
        })?;
        child(nav, "ol")?
    };
    let mut entries = Vec::new();
    let mut targets = HashMap::new();
    collect_targets(nav, path, ncx, &mut entries, &mut targets);
    targets.retain(|file, _| files.contains(&file.as_str()));
    (!targets.is_empty()).then_some((entries, targets))
}

fn collect_targets(
    list: Node<'_, '_>,
    path: &str,
    ncx: bool,
    entries: &mut Vec<TocEntry>,
    targets: &mut Targets,
) {
    let item_tag = if ncx { "navPoint" } else { "li" };
    for item in list.children().filter(|node| node.has_tag_name(item_tag)) {
        let link = if ncx {
            child(item, "content")
        } else {
            child(item, "a")
        };
        let href = link.and_then(|node| node.attribute(if ncx { "src" } else { "href" }));
        let label = if ncx {
            child(item, "navLabel")
        } else {
            link.or_else(|| child(item, "span"))
        };
        let title = label.map_or_else(String::new, text);
        let id = entries.len();
        entries.push(TocEntry {
            title,
            subtree_end: id + 1,
            start: None,
            span: None,
        });

        let nested = if ncx { Some(item) } else { child(item, "ol") };
        if let Some(nested) = nested {
            collect_targets(nested, path, ncx, entries, targets);
        }
        entries[id].subtree_end = entries.len();

        if let Some((file, anchor)) = href.and_then(|url| resolve(path, url)) {
            targets
                .entry(file)
                .or_default()
                .push(Target { anchor, entry: id });
        }
    }
}

fn index_html(html: &str, targets: &[Target], file: usize, toc: &mut [TocEntry]) -> usize {
    let document = parse_xml(html);
    let body = document
        .as_ref()
        .and_then(|doc| doc.descendants().find(|node| node.has_tag_name("body")));
    let start = Position {
        file,
        offset: body
            .and_then(|node| node.first_child())
            .map_or(0, |node| node.range().start),
    };
    let mut characters = 0;
    let mut anchors = HashMap::new();
    if let Some(body) = body {
        let mut hidden_until = 0;
        for node in body.descendants() {
            let offset = node.range().start;
            if offset < hidden_until {
                continue;
            }
            if node.is_text() {
                characters += node
                    .text()
                    .unwrap_or_default()
                    .chars()
                    .filter(|c| c.is_alphanumeric())
                    .count();
                continue;
            }
            if !node.is_element() {
                continue;
            }
            if matches!(node.tag_name().name(), "script" | "style" | "svg" | "math")
                || node.has_attribute("hidden")
            {
                hidden_until = node.range().end;
                continue;
            }
            if let Some(anchor) = node.attribute("id").or_else(|| node.attribute("name")) {
                let position = if node == body {
                    start
                } else {
                    Position { file, offset }
                };
                anchors.entry(anchor).or_insert(position);
            }
        }
    }
    for target in targets {
        toc[target.entry].start = if target.anchor.is_empty() {
            Some(start)
        } else {
            anchors.get(target.anchor.as_str()).copied()
        };
    }
    characters
}

fn index_toc_spans(entries: &mut [TocEntry], end: Position) {
    let mut next = vec![end; entries.len() + 1];
    for (id, entry) in entries.iter().enumerate().rev() {
        next[id] = entry.start.unwrap_or(next[id + 1]);
    }
    for (id, entry) in entries.iter_mut().enumerate() {
        let start = next[id];
        let end = next[entry.subtree_end];
        if start < end {
            entry.span = Some((start, end));
        }
    }
}

pub fn resolve(base: &str, href: &str) -> Option<(String, String)> {
    let (path, anchor) = href.split_once('#').unwrap_or((href, ""));
    let path = path.split_once('?').map_or(path, |(path, _)| path);
    let anchor = percent_encoding::percent_decode_str(anchor)
        .decode_utf8()
        .ok()?
        .into_owned();
    if path.is_empty() {
        return (!base.is_empty()).then(|| (base.to_owned(), anchor));
    }
    let path = percent_encoding::percent_decode_str(path)
        .decode_utf8()
        .ok()?;
    if path.starts_with("//")
        || path.split('/').next()?.contains(':')
        || path.contains(['\\', '\0'])
    {
        return None;
    }
    let dir = if path.starts_with('/') {
        ""
    } else {
        base.rsplit_once('/').map_or("", |(dir, _)| dir)
    };
    let mut segments: Vec<_> = dir.split('/').filter(|part| !part.is_empty()).collect();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                segments.pop()?;
            }
            segment => segments.push(segment),
        }
    }
    (!segments.is_empty()).then(|| (segments.join("/"), anchor))
}

fn slice_html(html: &str, slices: &[(usize, usize, usize)]) -> Option<Vec<(usize, String)>> {
    let mut parts = Vec::new();
    if let [(chapter, 0, usize::MAX)] = slices {
        return Some(vec![(*chapter, html.to_owned())]);
    }
    let document = parse_xml(html)?;
    let body = document
        .descendants()
        .find(|node| node.has_tag_name("body"))?;
    let Some(first) = body.first_child() else {
        return Some(parts);
    };
    let body_start = first.range().start;
    let body_end = body.last_child()?.range().end;
    let by_offset: HashMap<_, _> = body
        .descendants()
        .filter(|node| node.is_element() && *node != body)
        .map(|node| (node.range().start, node))
        .collect();
    for &(chapter, start, end) in slices {
        let start = start.max(body_start);
        let end = end.min(body_end);
        if start >= end {
            continue;
        }
        let mut fragment = String::new();
        if start > body_start {
            let ancestors: Vec<_> = by_offset
                .get(&start)?
                .ancestors()
                .skip(1)
                .take_while(|ancestor| *ancestor != body)
                .collect();
            for ancestor in ancestors.iter().rev() {
                fragment.push('<');
                fragment.push_str(ancestor.tag_name().name());
                fragment.push('>');
            }
        }
        fragment.push_str(&html[start..end]);
        if end < body_end {
            for ancestor in by_offset
                .get(&end)?
                .ancestors()
                .skip(1)
                .take_while(|ancestor| *ancestor != body)
            {
                fragment.push_str("</");
                fragment.push_str(ancestor.tag_name().name());
                fragment.push('>');
            }
        }
        parts.push((chapter, fragment));
    }
    Some(parts)
}
