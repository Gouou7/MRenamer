import type { SortingState } from "@tanstack/react-table";
import type { FileEntry } from "./types";
const collator = new Intl.Collator("en", {
  numeric: true,
  sensitivity: "variant",
});
export function orderEntries(
  entries: FileEntry[],
  sorting: SortingState,
): FileEntry[] {
  if (!sorting.length) return entries;
  const key = sorting[0]?.id ?? "originalName";
  const desc = sorting[0]?.desc ?? false;
  const value = (e: FileEntry) =>
    key === "kind" ? e.kind : key === "originalPath" ? e.path : e.name;
  return [...entries].sort(
    (a, b) =>
      (collator.compare(value(a), value(b)) ||
        collator.compare(a.path, b.path)) * (desc ? -1 : 1),
  );
}

export function moveEntry(
  entries: FileEntry[],
  activeId: string,
  targetId: string,
): FileEntry[] {
  const from = entries.findIndex((entry) => entry.id === activeId);
  const to = entries.findIndex((entry) => entry.id === targetId);
  if (from < 0 || to < 0 || from === to) return entries;
  const next = [...entries];
  next.splice(to, 0, next.splice(from, 1)[0]);
  return next;
}
