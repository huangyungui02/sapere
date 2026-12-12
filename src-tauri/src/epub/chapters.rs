use std::{collections::HashMap, fs, path::Path};

use comrak::{Arena, Options, format_commonmark, nodes::NodeValue, parse_document};
use serde::Serialize;
use surrealdb::types::SurrealValue;
use xberg::{
    OutputFormat,
    extraction::html::{ConversionOptions, convert_html_to_markdown},
};

use super::{
    analysis::{ChapterAnalysis, ImportPlan},
    toc::{self, ARCHIVE_URL, TocBook},
};

pub const MAX_EPUB_BYTES: usize = 64 * 1024 * 1024;
const IMAGE_EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "gif", "webp", "svg", "bmp", "avif"];

pub struct ExtractedBook {
    pub title: String,
    pub authors: Vec<String>,
    pub cover: Option<String>,
    pub text_characters: u32,
    pub ai_chapter_plan: bool,
    pub chapters: Vec<Chapter>,
}

#[derive(Serialize, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
pub struct Chapter {
    pub number: u32,
    pub title: String,
    pub markdown: String,
    pub analysis: Option<ChapterAnalysis>,
}

pub fn prepare(bytes: Vec<u8>, filename: &str) -> Result<TocBook, String> {
    let mut book = toc::read(bytes).ok_or("无法从 EPUB 读取有效的章节目录。")?;
    if book.title.is_empty() {
        book.title = filename
            .rsplit_once('.')
            .map_or(filename, |(stem, _)| stem)
            .to_owned();
    }
    Ok(book)
}

pub fn extract(
    mut book: TocBook,
    plan: Option<&ImportPlan>,
    directory: &Path,
) -> Result<ExtractedBook, String> {
    let mut images = HashMap::new();
    let mut chapters = Vec::new();
    let (sections, ai_chapter_plan) = book
        .sections(plan)
        .ok_or("无法从 EPUB 读取有效的章节目录。")?;
    for section in sections {
        let mut parts = Vec::new();
        for part in section.parts {
            // Resolve each part against its own archive path before combining parts.
            let path = part
                .path
                .split('/')
                .map(|segment| {
                    percent_encoding::utf8_percent_encode(
                        segment,
                        percent_encoding::NON_ALPHANUMERIC,
                    )
                    .to_string()
                })
                .collect::<Vec<_>>()
                .join("/");
            let options = ConversionOptions {
                base_url: Some(format!("{ARCHIVE_URL}{path}")),
                extract_metadata: false,
                ..Default::default()
            };
            let markdown =
                convert_html_to_markdown(&part.html, Some(options), Some(OutputFormat::Markdown))
                    .map_err(|error| format!("无法转换章节「{}」：{error}", section.title))?;
            let trimmed = markdown.trim();
            if !trimmed.is_empty() {
                parts.push(trimmed.to_owned());
            }
        }
        if parts.is_empty() {
            continue;
        }
        let markdown = save_images(&parts.join("\n\n"), &mut book, directory, &mut images)?;
        chapters.push(Chapter {
            number: chapters.len() as u32 + 1,
            title: section.title,
            markdown,
            analysis: None,
        });
    }
    if chapters.is_empty() {
        return Err("EPUB 中没有可读取的正文。".into());
    }
    let cover = save_cover(&mut book, directory)?;
    Ok(ExtractedBook {
        title: book.title,
        authors: book.authors,
        cover,
        text_characters: book.text_characters,
        ai_chapter_plan,
        chapters,
    })
}

fn save_cover(book: &mut TocBook, directory: &Path) -> Result<Option<String>, String> {
    let Some(path) = book.cover_path.clone() else {
        return Ok(None);
    };
    let Some(extension) = path
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase())
        .filter(|ext| IMAGE_EXTENSIONS.contains(&ext.as_str()))
    else {
        return Ok(None);
    };
    let Some(bytes) = book.read_image(&path) else {
        return Ok(None);
    };
    let filename = format!("cover.{extension}");
    fs::create_dir_all(directory)
        .and_then(|()| fs::write(directory.join(&filename), bytes))
        .map_err(|error| format!("无法保存书籍封面：{error}"))?;
    Ok(Some(filename))
}

fn save_images(
    markdown: &str,
    book: &mut TocBook,
    directory: &Path,
    images: &mut HashMap<String, String>,
) -> Result<String, String> {
    let options = markdown_options();
    let arena = Arena::new();
    let root = parse_document(&arena, markdown, &options);
    let mut changed = false;
    for node in root.descendants() {
        let mut ast = node.data.borrow_mut();
        let NodeValue::Image(image) = &mut ast.value else {
            continue;
        };
        let Some((path, _)) = image
            .url
            .strip_prefix(ARCHIVE_URL)
            .and_then(|href| toc::resolve("", href))
        else {
            continue;
        };
        if let Some(saved) = images.get(&path) {
            image.url.clone_from(saved);
        } else {
            let Some(extension) = path
                .rsplit_once('.')
                .map(|(_, ext)| ext.to_ascii_lowercase())
            else {
                continue;
            };
            if !IMAGE_EXTENSIONS.contains(&extension.as_str()) {
                continue;
            }
            let Some(bytes) = book.read_image(&path) else {
                continue;
            };
            let saved = format!("assets/{}.{extension}", images.len() + 1);
            fs::create_dir_all(directory.join("assets"))
                .and_then(|()| fs::write(directory.join(&saved), bytes))
                .map_err(|error| format!("无法保存章节图片：{error}"))?;
            image.url.clone_from(&saved);
            images.insert(path, saved);
        }
        changed = true;
    }
    if !changed {
        return Ok(markdown.to_owned());
    }
    let mut output = String::new();
    format_commonmark(root, &options, &mut output).expect("writing Markdown to a String");
    Ok(output.trim_end().to_owned())
}

fn markdown_options<'a>() -> Options<'a> {
    let mut options = Options::default();
    options.extension.table = true;
    options.extension.strikethrough = true;
    options.extension.footnotes = true;
    options.extension.tasklist = true;
    options
}
