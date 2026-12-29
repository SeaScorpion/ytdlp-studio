// Search with fields: "title: weld, channel: kiwi -shorts"
export type Field = "title" | "channel" | "category" | "tag";
export interface Term { field: Field | null; words: string[]; not: boolean }

const NAMES: Record<string, Field> = { title: "title", channel: "channel", creator: "channel", category: "category", tag: "tag", tags: "tag" };
/** Ignores case, and treats full-width letters and signs like ordinary ones. */
const norm = (s: string) => s.normalize("NFKC").toLowerCase();

/**
 * A field applies to the words after it, up to a comma or the next field.
 * Every term has to match. "-" leaves out what follows; quotes keep words together.
 */
export function parseSearch(input: string): Term[] {
  const terms: Term[] = [];
  let field: Field | null = null, not = false, words: string[] = [];
  const flush = () => { if (words.length) terms.push({ field, words, not }); words = []; };
  for (const m of norm(input).matchAll(/(-?)(title|channel|creator|category|tags?):|([,、])|(-?)"([^"]*)"?|(\S[^\s,、]*)/g)) {
    if (m[2]) { flush(); field = NAMES[m[2]]; not = m[1] === "-"; }
    else if (m[3]) { flush(); field = null; not = false; }
    else {
      let word = (m[5] ?? m[6]).trim(), out = m[4] === "-";
      if (m[6]?.startsWith("-")) { word = word.slice(1); out = true; }
      if (!word) continue;
      if (out) terms.push({ field, words: [word], not: true });
      else words.push(word);
    }
  }
  flush();
  return terms;
}

/** `all` is what plain words look in. Terms for fields missing from `fields` are ignored. */
export function matches(terms: Term[], fields: Partial<Record<Field, string>>, all: string): boolean {
  return terms.every((t) => {
    const text = t.field ? fields[t.field] : all;
    if (text === undefined) return true;
    const n = norm(text);
    return t.words.every((w) => n.includes(w)) !== t.not;
  });
}
