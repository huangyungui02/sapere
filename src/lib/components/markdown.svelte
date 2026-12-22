<script module lang="ts">
  import {
    buildUnsupportedHTML,
    defaultSanitizeUrl,
    type SanitizeUrlFn,
  } from "@humanspeak/svelte-markdown";
  import {
    FootnoteRef,
    FootnoteSection,
    markedFootnote,
  } from "@humanspeak/svelte-markdown/extensions/footnote";
  import { INLINE_KATEX_TOKEN, markedKatex } from "@humanspeak/svelte-markdown/extensions/katex";
  import katex from "katex";
  import type { MarkedExtension } from "@humanspeak/svelte-markdown";
  import markedCjkFriendly from "marked-cjk-friendly";

  const LOCAL_IMAGE_PATH = /^assets\/\d+\.(jpg|jpeg|png|gif|webp|svg|bmp|avif)$/;
  const EXTERNAL_LINK = /^(?:https?:|mailto:)/i;
  const INLINE_DOLLAR_RE = /^\$(?!\$)(?!\s)((?:\\.|[^\\\n$])*?(?:\\.|[^\s\\$]))\$(?![\d$])/;

  const inlineDollarKatex: MarkedExtension = {
    extensions: [
      {
        name: INLINE_KATEX_TOKEN,
        level: "inline",
        start(src) {
          const index = src.indexOf("$");
          return index === -1 ? undefined : index;
        },
        tokenizer(src) {
          const match = src.match(INLINE_DOLLAR_RE);
          if (!match) return;
          return {
            type: INLINE_KATEX_TOKEN,
            raw: match[0],
            text: match[1].trim(),
            displayMode: false,
          };
        },
      },
    ],
  };

  const extensions = [
    markedCjkFriendly(),
    markedKatex(),
    inlineDollarKatex,
    markedFootnote(),
  ];

  const renderers = {
    html: buildUnsupportedHTML(),
    footnoteRef: FootnoteRef,
    footnoteSection: FootnoteSection,
  };

  const sanitizeUrlNoImages: SanitizeUrlFn = (url, context) => {
    if (context.type === "image") return "";
    const safe = defaultSanitizeUrl(url, context);
    return EXTERNAL_LINK.test(safe) || safe.startsWith("#") ? safe : "";
  };

  const sanitizeUrlWithImages: SanitizeUrlFn = (url, context) => {
    if (context.type === "image") {
      const trimmed = url.trim();
      return LOCAL_IMAGE_PATH.test(trimmed) ? trimmed : "";
    }
    const safe = defaultSanitizeUrl(url, context);
    return EXTERNAL_LINK.test(safe) || safe.startsWith("#") ? safe : "";
  };

  function renderMath(text: string, displayMode: boolean): string {
    return katex.renderToString(text, {
      output: "mathml",
      throwOnError: false,
      displayMode,
    });
  }
</script>

<script lang="ts">
  import SvelteMarkdown, {
    type ImageSnippetProps,
    type LinkSnippetProps,
  } from "@humanspeak/svelte-markdown";
  import type { KatexSnippetProps } from "@humanspeak/svelte-markdown/extensions/katex";
  import { convertFileSrc } from "@tauri-apps/api/core";

  let {
    content,
    streaming = false,
    directory,
  }: {
    content: string;
    streaming?: boolean;
    directory?: string;
  } = $props();

  const base = $derived(directory?.replace(/[\\/]+$/, ""));
  const sanitizeUrl = $derived(base !== undefined ? sanitizeUrlWithImages : sanitizeUrlNoImages);
</script>

<SvelteMarkdown source={content} {streaming} {extensions} {renderers} {sanitizeUrl}>
  {#snippet link({ href, title, children }: LinkSnippetProps)}
    {#if href && EXTERNAL_LINK.test(href)}
      <a {href} {title} target="_blank" rel="noopener noreferrer">{@render children?.()}</a>
    {:else if href}
      <a {href} {title}>{@render children?.()}</a>
    {:else}
      {@render children?.()}
    {/if}
  {/snippet}

  {#snippet image({ href, title, text }: ImageSnippetProps)}
    {#if base !== undefined && href}
      <img src={convertFileSrc(`${base}/${href}`)} alt={text} {title} loading="lazy" />
    {/if}
  {/snippet}

  {#snippet inlineKatex({ text }: KatexSnippetProps)}
    <!-- eslint-disable-next-line svelte/no-at-html-tags -->
    {@html renderMath(text, false)}
  {/snippet}

  {#snippet blockKatex({ text }: KatexSnippetProps)}
    <!-- eslint-disable-next-line svelte/no-at-html-tags -->
    {@html renderMath(text, true)}
  {/snippet}
</SvelteMarkdown>
