import { invoke, isTauri } from "@tauri-apps/api/core";
import type { AppError } from "./types";

type Values = Record<string, string>;
type Group = "settings" | "uiState";
type Snapshot = { settings: Values; uiState: Values; issues: AppError[] };
export const preferenceDefaults: Values = {
  "renamer.theme": "system",
  "renamer.language": "system",
  "renamer.includeFiles": "true",
  "renamer.includeFolders": "true",
  "renamer.recursive": "false",
};
const layoutKey = (key: string) =>
  key === "mrenamer.sidebar-widths" ||
  key.startsWith("react-resizable-panels:renamer.vertical") ||
  key.startsWith("react-resizable-panels:renamer.columns.flat-v3");
let snapshot: Snapshot = { settings: {}, uiState: {}, issues: [] };
let initialized = false;
let serial: Promise<unknown> = Promise.resolve();
let timer: ReturnType<typeof setTimeout> | undefined;
let pendingLayout: Record<string, string> = {};
const errorEvent = "mrenamer-configuration-error";

export function configurationError(code: string, error: unknown): AppError {
  return {
    code,
    detail:
      typeof error === "object" && error !== null && "detail" in error
        ? String(error.detail)
        : String(error),
  };
}

export async function initializeConfiguration() {
  if (!isTauri()) return;
  try {
    const legacy: Values = {};
    try {
      for (let i = 0; i < localStorage.length; i++) {
        const key = localStorage.key(i)!;
        if (key in preferenceDefaults || layoutKey(key))
          legacy[key] = localStorage.getItem(key)!;
      }
    } catch {
      /* Native configuration remains available without WebView storage. */
    }
    snapshot = await invoke<Snapshot>("load_configuration", { legacy });
    initialized = true;
  } catch (error) {
    const code =
      typeof error === "object" && error !== null && "code" in error
        ? String(error.code)
        : "configurationRead";
    snapshot.issues.push(configurationError(code, error));
  }
}

export function subscribeConfigurationErrors(
  report: (error: AppError) => void,
) {
  const listener = (event: Event) =>
    report((event as CustomEvent<AppError>).detail);
  window.addEventListener(errorEvent, listener);
  for (const issue of snapshot.issues.splice(0)) report(issue);
  return () => window.removeEventListener(errorEvent, listener);
}

function enqueue<T>(work: () => Promise<T>): Promise<T> {
  const result = serial.catch(() => {}).then(work);
  // A failed write must not prevent retrying or saving other configuration.
  serial = result;
  void result.catch(() => {});
  return result;
}

function save(
  group: Group,
  changes: Record<string, string | null>,
  reset = false,
) {
  return enqueue(async () => {
    if (!initialized) throw new Error("Configuration is not loaded");
    return invoke<Values>("save_configuration", { group, changes, reset });
  });
}

export const settingsStorage = {
  getItem(key: string) {
    return isTauri()
      ? (snapshot.settings[key] ?? null)
      : localStorage.getItem(key);
  },
};

export async function savePreferences(changes: Values) {
  if (isTauri()) snapshot.settings = await save("settings", changes);
  else
    for (const [key, value] of Object.entries(changes))
      localStorage.setItem(key, value);
  window.dispatchEvent(new Event("mrenamer-settings-changed"));
}

function flushLayout(): Promise<unknown> {
  clearTimeout(timer);
  timer = undefined;
  const changes = pendingLayout;
  pendingLayout = {};
  if (!Object.keys(changes).length) return serial;
  const result = save("uiState", changes);
  void result.catch((error) => {
    // Retain failed changes so a later drag or close can retry them.
    const current = Object.fromEntries(
      Object.entries(changes).filter(
        ([key, value]) => snapshot.uiState[key] === value,
      ),
    );
    pendingLayout = { ...current, ...pendingLayout };
    window.dispatchEvent(
      new CustomEvent(errorEvent, {
        detail: configurationError("layoutSave", error),
      }),
    );
  });
  return result;
}

export const layoutStorage = {
  getItem(key: string) {
    return isTauri()
      ? (snapshot.uiState[key] ?? null)
      : localStorage.getItem(key);
  },
  setItem(key: string, value: string) {
    if (!isTauri()) {
      try {
        localStorage.setItem(key, value);
      } catch (error) {
        window.dispatchEvent(
          new CustomEvent(errorEvent, {
            detail: configurationError("layoutSave", error),
          }),
        );
      }
      return;
    }
    snapshot.uiState[key] = value;
    pendingLayout[key] = value;
    clearTimeout(timer);
    timer = setTimeout(() => {
      void flushLayout().catch(() => {});
    }, 100);
  },
};

export async function flushConfiguration() {
  if (!isTauri()) return;
  do {
    await flushLayout();
  } while (Object.keys(pendingLayout).length);
  await serial;
}

export async function resetPreferences() {
  if (isTauri()) snapshot.settings = await save("settings", {}, true);
  else
    for (const [key, value] of Object.entries(preferenceDefaults))
      localStorage.setItem(key, value);
  window.dispatchEvent(new Event("mrenamer-settings-changed"));
}

export async function resetLayout() {
  if (isTauri()) {
    await flushLayout();
    snapshot.uiState = await save("uiState", {}, true);
  } else {
    const keys = Array.from({ length: localStorage.length }, (_, i) =>
      localStorage.key(i)!,
    );
    for (const key of keys) if (layoutKey(key)) localStorage.removeItem(key);
  }
}
