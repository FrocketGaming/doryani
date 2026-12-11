// The game's own keywords in passive stat lines: the words Path of Exile 2 underlines in a
// passive's tooltip, which hold Alt to read. The words and their definitions are the game's
// (scripts/extract-keywords.mjs reads them from the install into keywords.json); this file finds
// them in a line and turns a definition into plain text.

export interface Keyword {
  /** The game's name for it ("Skill Speed"). */
  term: string;
  /** The game's definition, with its markup taken out. */
  text: string;
}

export interface KeywordData {
  keywords: Record<string, { term: string; text: string }>;
  /** A stat line with its numbers as # (see `skeleton`), and the words the game marks in it. */
  lines: Record<string, [string, string][]>;
}

export type KeywordPart = { text: string; keyword?: Keyword };

/** A line with its numbers as #, as scripts/extract-keywords.mjs keys the lines. Keep the two the same. */
export const skeleton = (s: string): string =>
  s.replace(/\{[^}]*\}/g, "#").replace(/[+-]?\d+(?:\.\d+)?/g, "#").replace(/[+-]?#/g, "#").replace(/\s+/g, " ").trim().toLowerCase();

/** The game's text markup taken out: `[Id|words]` and `[Id]` become their words, `<style>{text}` its text. */
export function plainText(text: string): string {
  let out = text.replace(/\[([^\]|]+)(?:\|([^\]]*))?\]/g, (_, id: string, words?: string) => words ?? id);
  // Styles nest (`<italic>{<rgb(1,2,3)>{text}}`): unwrapped from the inside out.
  for (let prev = ""; prev !== out; ) {
    prev = out;
    out = out.replace(/<[^<>{}]*>\{([^{}]*)\}/g, "$1");
  }
  return out.replace(/<<[^>]*>>/g, "").trim();
}

export class Keywords {
  private cache = new Map<string, Keyword>();
  private data: KeywordData;
  constructor(data: KeywordData) {
    this.data = data;
  }

  get(id: string): Keyword | undefined {
    let k = this.cache.get(id);
    const raw = this.data.keywords[id];
    if (!k && raw) {
      k = { term: raw.term, text: plainText(raw.text) };
      this.cache.set(id, k);
    }
    return k;
  }

  /** `line` cut into plain stretches and the keywords the game marks in it, in order. */
  mark(line: string): KeywordPart[] {
    const marks = this.data.lines[skeleton(line)];
    if (!marks) return [{ text: line }];
    const parts: KeywordPart[] = [];
    let at = 0;
    for (const [words, id] of marks) {
      const i = line.indexOf(words, at);
      const keyword = this.get(id);
      if (i < 0 || !keyword) continue;
      if (i > at) parts.push({ text: line.slice(at, i) });
      parts.push({ text: words, keyword });
      at = i + words.length;
    }
    if (at < line.length) parts.push({ text: line.slice(at) });
    return parts;
  }
}
