import { convertFileSrc } from "@tauri-apps/api/core";
import DOMPurify from "dompurify";
import { Marked, type RendererObject } from "marked";
import markedCjkFriendly from "marked-cjk-friendly";

const LOCAL_IMAGE_PATH = /^assets\/\d+\.(jpg|jpeg|png|gif|webp|svg|bmp|avif)$/;
const EXTERNAL_LINK = /^(?:https?:|mailto:)/i;
const ALLOWED_URI = /^(?:(?:https?|mailto|asset):|#)/i;

function escapeAttr(value: string): string {
  return value
    .replaceAll("&", "&amp;")
    .replaceAll('"', "&quot;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;");
}

export function renderMarkdown(markdown: string, directory?: string): string {
  const base = directory?.replace(/[\\/]+$/, "");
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

  const parser = new Marked({ async: false, gfm: true, renderer }, markedCjkFriendly());
  const rawHtml = parser.parse(markdown) as string;

  return DOMPurify.sanitize(rawHtml, {
    ADD_ATTR: ["target", "rel", "loading"],
    ALLOWED_URI_REGEXP: ALLOWED_URI,
  });
}
