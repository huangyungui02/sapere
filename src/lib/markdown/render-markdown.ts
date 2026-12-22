import { convertFileSrc } from "@tauri-apps/api/core";
import DOMPurify from "dompurify";
import { Marked, type RendererObject } from "marked";
import markedCjkFriendly from "marked-cjk-friendly";
import markedFootnote from "marked-footnote";
import markedKatex from "marked-katex-extension";
import remend from "remend";

const LOCAL_IMAGE_PATH = /^assets\/\d+\.(jpg|jpeg|png|gif|webp|svg|bmp|avif)$/;
const EXTERNAL_LINK = /^(?:https?:|mailto:)/i;
const ALLOWED_URI = /^(?:(?:https?|mailto|asset):|#)/i;

const KATEX_OPTIONS = {
  output: "mathml" as const,
  throwOnError: false,
  nonStandard: true,
};

const REMEND_OPTIONS = {
  images: false,
  linkMode: "text-only" as const,
};

const SANITIZE_OPTIONS = {
  USE_PROFILES: { html: true, mathMl: true },
  ADD_ATTR: ["target", "rel", "loading"],
  ALLOWED_URI_REGEXP: ALLOWED_URI,
};

function escapeAttr(value: string): string {
  return value
    .replaceAll("&", "&amp;")
    .replaceAll('"', "&quot;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;");
}

function render(
  markdown: string,
  options: { directory?: string; footnotePrefix?: string } = {},
): string {
  const base = options.directory?.replace(/[\\/]+$/, "");
  const renderer: RendererObject = {
    html() {
      return "";
    },
    image({ href, title, text }) {
      if (base === undefined || !href || !LOCAL_IMAGE_PATH.test(href)) {
        return "";
      }
      const src = escapeAttr(convertFileSrc(`${base}/${href}`));
      const alt = escapeAttr(text);
      const titleAttr = title ? ` title="${escapeAttr(title)}"` : "";
      return `<img src="${src}" alt="${alt}"${titleAttr} loading="lazy">`;
    },
    link({ href, title, tokens }) {
      const label = this.parser.parseInline(tokens);
      if (!href) {
        return label;
      }
      if (EXTERNAL_LINK.test(href)) {
        const titleAttr = title ? ` title="${escapeAttr(title)}"` : "";
        return `<a href="${escapeAttr(href)}"${titleAttr} target="_blank" rel="noopener noreferrer">${label}</a>`;
      }
      if (href.startsWith("#")) {
        const titleAttr = title ? ` title="${escapeAttr(title)}"` : "";
        return `<a href="${escapeAttr(href)}"${titleAttr}>${label}</a>`;
      }
      return label;
    },
  };

  const parser = new Marked(
    { async: false, gfm: true, renderer },
    markedCjkFriendly(),
    markedKatex(KATEX_OPTIONS),
    markedFootnote(
      options.footnotePrefix ? { prefixId: `${options.footnotePrefix}-` } : undefined,
    ),
  );
  const rawHtml = parser.parse(markdown) as string;

  return DOMPurify.sanitize(rawHtml, SANITIZE_OPTIONS);
}

export function renderMarkdown(markdown: string, directory?: string): string {
  return render(markdown, { directory });
}

export function renderChatMarkdown(
  markdown: string,
  options: { complete?: boolean; footnotePrefix?: string } = {},
): string {
  const source = options.complete === false ? remend(markdown, REMEND_OPTIONS) : markdown;
  return render(source, { footnotePrefix: options.footnotePrefix });
}
