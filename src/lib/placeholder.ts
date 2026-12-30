/** Shades of grey for games without a picture. The same name always looks the same. */

export interface PlaceholderLook {
  from: string;
  to: string;
  mark: string;
  letter: string;
}

function hash(text: string): number {
  let value = 2166136261;
  for (const character of text) {
    value = Math.imul(value ^ (character.codePointAt(0) ?? 0), 16777619);
  }
  return value >>> 0;
}

export function placeholderLook(name: string): PlaceholderLook {
  const value = hash(name.trim().toLowerCase());
  // Dark enough that white text always stays readable.
  const light = 22 + (value % 15);
  const dark = 7 + ((value >>> 9) % 7);
  const letter = name.trim().match(/[\p{L}\p{N}]/u)?.[0] ?? "?";
  return {
    from: `hsl(0 0% ${light}%)`,
    to: `hsl(0 0% ${dark}%)`,
    mark: "hsl(0 0% 100% / 0.13)",
    letter: letter.toLocaleUpperCase(),
  };
}
