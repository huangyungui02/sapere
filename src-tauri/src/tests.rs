use std::io::{Cursor, Write};

use zip::{ZipWriter, write::SimpleFileOptions};

use crate::{chapter_analysis::ImportPlan, chapters};

fn epub_without_navigation() -> Vec<u8> {
    zip_epub([
        ("mimetype", "application/epub+zip"),
        (
            "META-INF/container.xml",
            r#"<?xml version="1.0"?>
            <container xmlns="urn:oasis:names:tc:opendocument:xmlns:container" version="1.0">
                <rootfiles><rootfile full-path="book.opf" media-type="application/oebps-package+xml"/></rootfiles>
            </container>"#,
        ),
        (
            "book.opf",
            r#"<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id">
            <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
                <dc:identifier id="id">urn:sapere:fixture</dc:identifier>
                <dc:title>学习实验笔记</dc:title><dc:creator>林明</dc:creator><dc:language>zh</dc:language>
            </metadata>
            <manifest>
                <item id="a" href="a.xhtml" media-type="application/xhtml+xml"/>
                <item id="b" href="b.xhtml" media-type="application/xhtml+xml"/>
                <item id="figure" href="images/figure.svg" media-type="image/svg+xml"/>
            </manifest>
            <spine><itemref idref="b"/><itemref idref="a"/></spine>
            </package>"#,
        ),
        (
            "a.xhtml",
            r#"<html xmlns="http://www.w3.org/1999/xhtml"><head><title>迁移</title></head>
            <body><h1>迁移</h1><p>回忆和应用是不同的练习。</p><p>同章的第二段。</p></body></html>"#,
        ),
        (
            "b.xhtml",
            r#"<html xmlns="http://www.w3.org/1999/xhtml"><head><title>反馈</title></head>
            <body><h1>反馈</h1><p>先回忆，再对照。</p>
            <h2>小节</h2><p>这里有<strong>重点</strong>和<em>强调</em>。</p>
            <ul><li>第一项</li><li>第二项</li></ul>
            <p><img src="images/figure.svg" alt="反馈图"/></p></body></html>"#,
        ),
        (
            "images/figure.svg",
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><rect width="20" height="10" fill="#345"/></svg>"##,
        ),
    ])
}

fn zip_epub<'a>(entries: impl IntoIterator<Item = (&'a str, &'a str)>) -> Vec<u8> {
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    for (path, content) in entries {
        archive
            .start_file(path, SimpleFileOptions::default())
            .unwrap();
        archive.write_all(content.as_bytes()).unwrap();
    }
    archive.finish().unwrap().into_inner()
}

pub(super) fn toc_fixture(use_ncx: bool) -> Vec<u8> {
    let navigation = if use_ncx {
        r#"<item id="toc" href="toc.ncx" media-type="application/x-dtbncx+xml"/>"#
    } else {
        r#"<item id="toc" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>"#
    };
    let package = format!(
        r#"<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id">
        <metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>目录测试</dc:title><dc:creator>测试作者</dc:creator></metadata>
        <manifest>{navigation}<item id="main" href="text/main.xhtml" media-type="application/xhtml+xml"/>
        <item id="extra" href="text/extra.xhtml" media-type="application/xhtml+xml"/>
        <item id="picture" href="assets/a%20b.svg" media-type="image/svg+xml"/></manifest>
        <spine toc="toc"><itemref idref="main"/><itemref idref="extra"/></spine></package>"#
    );
    zip_epub([
        ("mimetype", "application/epub+zip"),
        (
            "META-INF/container.xml",
            r#"<container><rootfiles><rootfile full-path="OPS/book.opf"/></rootfiles></container>"#,
        ),
        ("OPS/book.opf", &package),
        (
            "OPS/nav.xhtml",
            r##"<html xmlns:epub="http://www.idpf.org/2007/ops"><body><nav epub:type="toc"><ol>
            <li><a href="text/main.xhtml#first">第一部分</a><ol>
            <li><a href="text/main.xhtml#first">目录第一章</a></li>
            <li><a href="text/main.xhtml#missing">失效链接</a></li>
            <li><a href="text/main.xhtml#second">目录第二章</a></li>
            </ol></li>
            </ol></nav></body></html>"##,
        ),
        (
            "OPS/toc.ncx",
            r##"<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/"><navMap>
            <navPoint><navLabel><text>第一部分</text></navLabel><content src="text/main.xhtml#first"/>
            <navPoint><navLabel><text>目录第一章</text></navLabel><content src="text/main.xhtml#first"/></navPoint>
            <navPoint><navLabel><text>失效链接</text></navLabel><content src="text/main.xhtml#missing"/></navPoint>
            <navPoint><navLabel><text>目录第二章</text></navLabel><content src="text/main.xhtml#second"/></navPoint>
            </navPoint>
            </navMap></ncx>"##,
        ),
        (
            "OPS/text/main.xhtml",
            r#"<html xmlns="http://www.w3.org/1999/xhtml"><body><section>
            <p>目录前的内容</p>
            <p id="first">第一章原文</p><h2>第一小节</h2>
            <blockquote>普通引文</blockquote><ol><li>有序项目</li></ol>
            <svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink">
                <title>示意图</title><image xlink:href="../assets/a%20b.svg"/>
            </svg><h2 id="second">第二章原文</h2>
            </section></body></html>"#,
        ),
        (
            "OPS/text/extra.xhtml",
            r#"<html xmlns="http://www.w3.org/1999/xhtml"><body><p>第二章续页</p></body></html>"#,
        ),
        (
            "OPS/assets/a b.svg",
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"/>"#,
        ),
    ])
}

#[test]
fn extracts_navigation_chapters_and_saves_relative_images() {
    for use_ncx in [false, true] {
        let directory = tempfile::tempdir().unwrap();
        let book = chapters::extract(
            chapters::prepare(toc_fixture(use_ncx), "sample.epub").unwrap(),
            None,
            directory.path(),
        )
        .unwrap();
        assert_eq!(book.title, "目录测试");
        assert_eq!(book.authors, ["测试作者"]);
        let [first, second] = book.chapters.as_slice() else {
            panic!("expected two directory chapters");
        };
        assert_eq!(first.title, "目录第一章");
        assert!(!first.markdown.contains("目录前的内容"));
        assert!(!first.markdown.contains("目录第一章"));
        assert!(first.markdown.contains("## 第一小节"));
        assert!(first.markdown.contains("> 普通引文"));
        assert!(first.markdown.contains("第一章原文"));
        assert!(first.markdown.contains("1. 有序项目"));
        assert!(first.markdown.contains("![示意图](assets/1.svg)"));
        assert!(directory.path().join("assets/1.svg").is_file());
        assert!(!first.markdown.contains("第二章原文"));
        assert_eq!(second.title, "目录第二章");
        assert!(second.markdown.contains("第二章原文"));
        assert!(second.markdown.contains("第二章续页"));
        assert!(!second.markdown.contains("assets/"));
    }
}

#[test]
fn extraction_requires_navigation_even_when_body_has_headings() {
    let error = chapters::prepare(epub_without_navigation(), "实验.epub")
        .err()
        .expect("EPUB without navigation should be rejected");
    assert_eq!(error, "无法从 EPUB 读取有效的章节目录。");
}

#[test]
fn sends_only_titles_and_keeps_only_selected_chapter_ranges() {
    let directory = tempfile::tempdir().unwrap();
    let prepare = || chapters::prepare(toc_fixture(false), "sample.epub").unwrap();
    assert_eq!(
        prepare().directory(),
        serde_json::json!({
            "text_characters": 33,
            "toc": [
                { "id": 0, "title": "第一部分" },
                { "id": 1, "title": "目录第一章" },
                { "id": 3, "title": "目录第二章" }
            ]
        })
    );
    let import = |chapter_ids| {
        chapters::extract(
            prepare(),
            Some(&ImportPlan { chapter_ids }),
            directory.path(),
        )
        .unwrap()
    };

    let book = import(vec![1]);
    assert!(book.ai_chapter_plan);
    assert_eq!(book.chapters.len(), 1);
    assert_eq!(book.chapters[0].title, "目录第一章");
    assert!(!book.chapters[0].markdown.contains("第二章"));

    let book = import(vec![3]);
    assert!(book.ai_chapter_plan);
    assert_eq!(book.chapters.len(), 1);
    assert!(book.chapters[0].markdown.contains("第二章续页"));
    assert!(!book.chapters[0].markdown.contains("第一章"));

    let book = import(vec![0]);
    assert!(book.ai_chapter_plan);
    assert_eq!(book.chapters.len(), 1);
    assert_eq!(book.chapters[0].title, "第一部分");
    assert!(book.chapters[0].markdown.contains("第一章原文"));
    assert!(book.chapters[0].markdown.contains("第二章原文"));

    let book = import(vec![0, 1]);
    assert!(!book.ai_chapter_plan);
    assert_eq!(book.chapters.len(), 2);
}
