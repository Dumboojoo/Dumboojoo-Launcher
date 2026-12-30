import { describe, expect, it } from "vitest";
import { readNotes } from "./notes";

const NOTES = `### English

- **Backups:** save \`everything\`
  in one file
- See [the guide](https://example.org)

### Deutsch

#### Neu
- Sicherungen
Viel Spaß!
`;

describe("readNotes", () => {
  it("shows the wanted language", () => {
    expect(readNotes(NOTES, ["Deutsch", "English"])).toEqual([
      { kind: "heading", text: "Neu" },
      { kind: "item", text: "Sicherungen" },
      { kind: "text", text: "Viel Spaß!" },
    ]);
  });

  it("falls back to English and removes markup", () => {
    expect(readNotes(NOTES, ["Français", "English"])).toEqual([
      { kind: "item", text: "Backups: save everything in one file" },
      { kind: "item", text: "See the guide" },
    ]);
  });

  it("shows everything if there are no languages", () => {
    expect(readNotes("Just a text", ["Deutsch"])).toEqual([{ kind: "text", text: "Just a text" }]);
    expect(readNotes("", ["Deutsch"])).toEqual([]);
  });
});
