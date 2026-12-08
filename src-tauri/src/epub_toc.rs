//! Chapter boundaries from EPUB 3 navigation documents and EPUB 2 NCX files.

use std::{
    collections::HashMap,
    io::{Cursor, Read},
};

use roxmltree::{Document, Node, ParsingOptions};
use zip::ZipArchive;

const MAX_MEMBER_BYTES: u64 = 16 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 128 * 1024 * 1024;
pub const ARCHIVE_URL: &str = "https://epub.invalid/";

struct Archive<'a> {
    zip: ZipArchive<Cursor<&'a [u8]>>,
    remaining: u64,
}

impl<'a> Archive<'a> {
    fn open(bytes: &'a [u8]) -> Option<Self> {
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
    title: String,
}

pub struct TocBook<'a> {
    pub title: String,
    pub authors: Vec<String>,
    pub sections: Vec<Section>,
    archive: Archive<'a>,
}

pub struct Section {
    pub title: String,
    pub parts: Vec<Part>,
}

pub struct Part {
    pub path: String,
    pub html: String,
}

impl TocBook<'_> {
    pub fn read_image(&mut self, path: &str) -> Option<Vec<u8>> {
        self.archive.read(path).filter(|bytes| !bytes.is_empty())
    }
}

pub fn read(bytes: &[u8]) -> Option<TocBook<'_>> {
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
    let mut targets = read_targets(&mut archive, &navigation.path, ncx, &files)?;

    let mut sections: Vec<Section> = Vec::new();
    for path in files {
        let points = targets.remove(path).unwrap_or_default();
        if sections.is_empty() && points.is_empty() {
            continue;
        }
        let html = unwrap_svg_images(archive.text(path)?);
        for (title, html) in split_html(&html, &points)? {
            if let Some(title) = title {
                sections.push(Section {
                    title,
                    parts: Vec::new(),
                });
            }
            if let Some(section) = sections.last_mut()
                && !html.trim().is_empty()
            {
                section.parts.push(Part {
                    path: path.to_owned(),
                    html,
                });
            }
        }
    }

    let metadata = child(root, "metadata");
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
        sections,
        archive,
    })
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

fn read_targets(
    archive: &mut Archive<'_>,
    path: &str,
    ncx: bool,
    files: &[&str],
) -> Option<HashMap<String, Vec<Target>>> {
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
    let mut targets = HashMap::new();
    collect_targets(nav, path, ncx, files, &mut targets);
    (!targets.is_empty()).then_some(targets)
}

fn collect_targets(
    list: Node<'_, '_>,
    path: &str,
    ncx: bool,
    files: &[&str],
    targets: &mut HashMap<String, Vec<Target>>,
) {
    let item_tag = if ncx { "navPoint" } else { "li" };
    for item in list.children().filter(|node| node.has_tag_name(item_tag)) {
        let link = if ncx {
            child(item, "content")
        } else {
            child(item, "a")
        };
        let href = link.and_then(|node| node.attribute(if ncx { "src" } else { "href" }));
        let label = if ncx { child(item, "navLabel") } else { link };
        let target = href
            .and_then(|url| resolve(path, url))
            .filter(|(file, _)| files.contains(&file.as_str()))
            .zip(label.map(text).filter(|title| !title.is_empty()));
        if let Some(((file, anchor), title)) = target {
            targets
                .entry(file)
                .or_default()
                .push(Target { anchor, title });
        } else if ncx {
            collect_targets(item, path, true, files, targets);
        } else if let Some(nested) = child(item, "ol") {
            collect_targets(nested, path, false, files, targets);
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

fn split_html(html: &str, targets: &[Target]) -> Option<Vec<(Option<String>, String)>> {
    if targets.iter().all(|target| target.anchor.is_empty()) {
        return Some(vec![(
            targets.first().map(|target| target.title.clone()),
            html.to_owned(),
        )]);
    }
    let document = parse_xml(html)?;
    let body = document
        .descendants()
        .find(|node| node.has_tag_name("body"))?;
    let (first, last) = (body.first_child()?, body.last_child()?);
    let start = first.range().start;
    let end = last.range().end;
    let by_id: HashMap<_, _> = body
        .descendants()
        .filter(|node| node.is_element())
        .filter_map(|node| {
            node.attribute("id")
                .or_else(|| node.attribute("name"))
                .map(|id| (id, node))
        })
        .collect();
    let mut boundaries: Vec<_> = targets
        .iter()
        .map(|target| {
            if target.anchor.is_empty() {
                Some((start, None, Some(target.title.clone())))
            } else {
                let node = *by_id.get(target.anchor.as_str())?;
                if node == body {
                    Some((start, None, Some(target.title.clone())))
                } else {
                    Some((node.range().start, Some(node), Some(target.title.clone())))
                }
            }
        })
        .collect::<Option<Vec<_>>>()?;
    boundaries.sort_by_key(|(offset, _, _)| *offset);
    boundaries.dedup_by_key(|(offset, _, _)| *offset);
    if boundaries
        .first()
        .is_none_or(|(offset, _, _)| *offset > start)
    {
        boundaries.insert(0, (start, None, None));
    }
    boundaries.push((end, None, None));
    Some(
        boundaries
            .windows(2)
            .map(|pair| {
                let (start, left, title) = &pair[0];
                let (end, right, _) = pair[1];
                let mut fragment = String::new();
                if let Some(left) = left {
                    let ancestors: Vec<_> = left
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
                fragment.push_str(&html[*start..end]);
                if let Some(right) = right {
                    for ancestor in right
                        .ancestors()
                        .skip(1)
                        .take_while(|ancestor| *ancestor != body)
                    {
                        fragment.push_str("</");
                        fragment.push_str(ancestor.tag_name().name());
                        fragment.push('>');
                    }
                }
                (title.clone(), fragment)
            })
            .collect(),
    )
}
