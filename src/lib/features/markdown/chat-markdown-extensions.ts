import type { Extension } from "svelte-streamdown";

const STRONG_SPAN = /^\*\*(?![\s*])([^*\\`$\[\]\r\n]+)(?<!\s)\*\*(?!\*)/u;
const OPENING_MARK = /^[\p{Ps}\p{Pi}"']/u;
const CLOSING_MARK = /[)）】〕〉》」』〗。．，、！？：；”’]$/u;
const CJK_BEFORE = /[\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Hangul}]$/u;
const CJK_AFTER = /^[\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Hangul}]/u;

export const chatMarkdownExtensions: Extension[] = [
  {
    name: "cjkStrong",
    level: "inline",
    tokenizer(source, tokens) {
      const match = STRONG_SPAN.exec(source);
      if (!match) return;

      const [raw, text] = match;
      const previous = tokens.at(-1)?.raw.slice(-2) ?? "";
      const next = source.slice(raw.length);
      // Relax either boundary when punctuation and a CJK letter touch the delimiter.
      const opensAfterCjk = OPENING_MARK.test(text) && CJK_BEFORE.test(previous);
      const closesBeforeCjk = CLOSING_MARK.test(text) && CJK_AFTER.test(next);
      const standardOpen = !/^[\p{P}\p{S}]/u.test(text) || /(?:[\s\p{P}\p{S}]|^)$/u.test(previous);
      const standardClose = !/[\p{P}\p{S}]$/u.test(text) || /^(?:[\s\p{P}\p{S}]|$)/u.test(next);
      if (!(opensAfterCjk && standardClose) && !(closesBeforeCjk && (standardOpen || opensAfterCjk))) {
        return;
      }

      return { type: "strong", raw, text, tokens: this.lexer.inlineTokens(text) };
    },
  },
];
