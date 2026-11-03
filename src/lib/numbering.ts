// Convert the start field between its stored ordinal and its letter notation.
// Rename sequences themselves are calculated by Rust.
export function formatLetterStart(start: number, style: "upper" | "lower") {
  if (!Number.isSafeInteger(start) || start < 1) return "";
  let letters = "";
  let remaining = start;
  const base = style === "upper" ? 65 : 97;
  while (remaining > 0) {
    remaining -= 1;
    letters = String.fromCharCode(base + (remaining % 26)) + letters;
    remaining = Math.floor(remaining / 26);
  }
  return letters;
}

export function parseLetterStart(text: string): number | null {
  if (!/^[a-z]+$/i.test(text)) return null;
  let start = 0;
  for (const letter of text.toUpperCase()) {
    start = start * 26 + (letter.charCodeAt(0) - 64);
    if (!Number.isSafeInteger(start)) return null;
  }
  return start;
}
