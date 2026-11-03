import { describe, expect, it } from "vitest";
import { formatLetterStart, parseLetterStart } from "./numbering";
import { createRule, summarize } from "./types";

describe("letter start notation", () => {
  it.each([
    [1, "A"],
    [26, "Z"],
    [27, "AA"],
    [52, "AZ"],
    [53, "BA"],
    [702, "ZZ"],
    [703, "AAA"],
  ] as const)("preserves ordinal %i across letter styles", (start, letters) => {
    expect(formatLetterStart(start, "upper")).toBe(letters);
    expect(formatLetterStart(start, "lower")).toBe(letters.toLowerCase());
    expect(parseLetterStart(letters)).toBe(start);
    expect(parseLetterStart(letters.toLowerCase())).toBe(start);
  });
  it("rejects incomplete, invalid and unsafe input", () => {
    for (const text of [
      "",
      "26",
      "A1",
      "A A",
      " A",
      "Ä",
      "Ａ",
      "ZZZZZZZZZZZZ",
    ]) {
      expect(parseLetterStart(text)).toBeNull();
    }
    for (const start of [0, -1, 1.5, Infinity, Number.MAX_SAFE_INTEGER + 1]) {
      expect(formatLetterStart(start, "upper")).toBe("");
    }
    const limit = formatLetterStart(Number.MAX_SAFE_INTEGER, "upper");
    expect(parseLetterStart(limit)).toBe(Number.MAX_SAFE_INTEGER);
    expect(parseLetterStart(limit + "A")).toBeNull();
  });
  it("formats existing numeric rule settings in the summary without changing them", () => {
    const rule = createRule("number");
    if (rule.config.type !== "number") throw new Error("Expected numbering");
    rule.config.style = "lower";
    rule.config.start = 27;
    expect(summarize(rule, (key) => key)).toBe("numberLower · start aa");
    expect(rule.config.start).toBe(27);
  });
});
