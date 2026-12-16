import { invoke, isTauri } from "@tauri-apps/api/core";
import type {
  AppError,
  PresetDetail,
  PresetList,
  PresetRule,
  PresetSummary,
  RenameRule,
} from "./types";

const STORAGE_KEY = "renamer.presets";
const MAX_NAME_LENGTH = 64;
const RESERVED_WINDOWS_NAMES = new Set([
  "CON",
  "PRN",
  "AUX",
  "NUL",
  "COM1",
  "COM2",
  "COM3",
  "COM4",
  "COM5",
  "COM6",
  "COM7",
  "COM8",
  "COM9",
  "LPT1",
  "LPT2",
  "LPT3",
  "LPT4",
  "LPT5",
  "LPT6",
  "LPT7",
  "LPT8",
  "LPT9",
]);

type StoredPreset = {
  name: string;
  updatedAt: number;
  rules: PresetRule[];
};

function makeError(
  code: string,
  detail: string,
  params?: Record<string, string>,
): AppError {
  return params ? { code, detail, params } : { code, detail };
}

export function validatePresetName(raw: string): string | null {
  const trimmed = raw.trim();
  if (
    !trimmed ||
    trimmed === "." ||
    trimmed === ".." ||
    Array.from(trimmed).length > MAX_NAME_LENGTH ||
    trimmed.endsWith(".") ||
    trimmed.endsWith(" ") ||
    /[\x00-\x1f\x7f/\\:*?"<>|]/.test(trimmed)
  ) {
    return null;
  }
  const base = trimmed.split(".")[0].toUpperCase();
  if (RESERVED_WINDOWS_NAMES.has(base)) return null;
  return trimmed;
}

export function toPresetRules(rules: RenameRule[]): PresetRule[] {
  return rules.map(({ enabled, scope, config }) => ({
    enabled,
    scope,
    config: structuredClone(config),
  }));
}

function readBrowserPresets(): StoredPreset[] {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed.filter(
      (item): item is StoredPreset =>
        typeof item === "object" &&
        item !== null &&
        typeof item.name === "string" &&
        typeof item.updatedAt === "number" &&
        Array.isArray(item.rules),
    );
  } catch {
    return [];
  }
}

function writeBrowserPresets(items: StoredPreset[]) {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(items));
  } catch (error) {
    throw makeError("presetSave", String(error));
  }
}

function summarizeStored(item: StoredPreset): PresetSummary {
  return {
    name: item.name,
    ruleCount: item.rules.length,
    ruleTypes: item.rules.map((r) => r.config.type),
    updatedAt: item.updatedAt,
  };
}

export async function listPresets(): Promise<PresetList> {
  if (isTauri()) return invoke<PresetList>("list_presets");
  const entries = readBrowserPresets()
    .map(summarizeStored)
    .sort(
      (a, b) =>
        b.updatedAt - a.updatedAt ||
        a.name.toLowerCase().localeCompare(b.name.toLowerCase()),
    );
  return { entries, issues: [] };
}

export async function loadPreset(name: string): Promise<PresetDetail> {
  if (isTauri()) return invoke<PresetDetail>("load_preset", { name });
  const clean = validatePresetName(name);
  if (!clean) throw makeError("presetNameInvalid", name);
  const found = readBrowserPresets().find(
    (item) => item.name.toLowerCase() === clean.toLowerCase(),
  );
  if (!found) throw makeError("presetNotFound", clean);
  return {
    name: found.name,
    updatedAt: found.updatedAt,
    rules: found.rules.map((r) => ({
      id: crypto.randomUUID(),
      enabled: r.enabled,
      scope: r.scope,
      config: structuredClone(r.config),
    })),
  };
}

export async function savePreset(
  name: string,
  rules: RenameRule[],
  overwrite: boolean,
): Promise<PresetSummary> {
  const payload = toPresetRules(rules);
  if (isTauri()) {
    return invoke<PresetSummary>("save_preset", {
      name,
      rules: payload,
      overwrite,
    });
  }
  const clean = validatePresetName(name);
  if (!clean) throw makeError("presetNameInvalid", name);
  if (!payload.length) throw makeError("presetEmpty", "empty rules");
  const items = readBrowserPresets();
  const index = items.findIndex(
    (item) => item.name.toLowerCase() === clean.toLowerCase(),
  );
  if (index >= 0 && !overwrite) {
    throw makeError("presetExists", clean, { name: clean });
  }
  const next: StoredPreset = {
    name: clean,
    updatedAt: Math.floor(Date.now() / 1000),
    rules: payload,
  };
  if (index >= 0) items[index] = next;
  else items.push(next);
  writeBrowserPresets(items);
  return summarizeStored(next);
}

export async function deletePreset(name: string): Promise<void> {
  if (isTauri()) {
    await invoke("delete_preset", { name });
    return;
  }
  const clean = validatePresetName(name);
  if (!clean) throw makeError("presetNameInvalid", name);
  const items = readBrowserPresets();
  const next = items.filter(
    (item) => item.name.toLowerCase() !== clean.toLowerCase(),
  );
  if (next.length === items.length) throw makeError("presetNotFound", clean);
  writeBrowserPresets(next);
}
