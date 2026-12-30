/** One line of the release notes. They are shown as plain text, never as HTML. */
export interface NoteLine {
  kind: "heading" | "item" | "text";
  text: string;
}

const LANGUAGE = /^###\s+(.+?)\s*$/;

/** The part in the wanted language. Each language has a heading of its own. */
function section(notes: string, languages: string[]): string {
  const parts = new Map<string, string[]>();
  let current: string[] | undefined;
  for (const line of notes.split(/\r?\n/)) {
    const name = LANGUAGE.exec(line)?.[1];
    if (name) parts.set(name, (current = []));
    else current?.push(line);
  }
  for (const language of languages) {
    const found = parts.get(language);
    if (found) return found.join("\n");
  }
  return notes;
}

function plain(text: string): string {
  return text
    .replace(/\[([^\]]+)\]\([^)]*\)/g, "$1")
    .replace(/\*\*|`/g, "")
    .trim();
}

/** `languages` are the names of the headings, the best one first. */
export function readNotes(notes: string, languages: string[]): NoteLine[] {
  const lines: NoteLine[] = [];
  for (const raw of section(notes, languages).split("\n")) {
    const [, heading] = /^#{1,6}\s+(.*)$/.exec(raw) ?? [];
    const [, item] = /^\s*[-*]\s+(.*)$/.exec(raw) ?? [];
    const text = plain(heading ?? item ?? raw);
    if (!text) continue;
    const last = lines.at(-1);
    // A long line may go on in the next one.
    if (last?.kind === "item" && heading === undefined && item === undefined && /^\s/.test(raw)) {
      last.text += ` ${text}`;
      continue;
    }
    lines.push({
      kind: heading !== undefined ? "heading" : item !== undefined ? "item" : "text",
      text,
    });
  }
  return lines;
}
