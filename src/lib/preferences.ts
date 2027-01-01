import { useCallback, useEffect, useLayoutEffect, useState } from "react";
import i18n from "./i18n";
import { settingsStorage, savePreferences } from "./configuration";

export const logRetentionOptions = [
  "1d",
  "7d",
  "30d",
  "3mo",
  "1y",
  "forever",
  "off",
] as const;
type LogRetention = (typeof logRetentionOptions)[number];

function isLogRetention(value: unknown): value is LogRetention {
  return logRetentionOptions.some((option) => option === value);
}

export type Preferences = {
  theme: "system" | "light" | "dark";
  language: "system" | "zh-CN" | "en";
  includeFiles: boolean;
  includeFolders: boolean;
  recursive: boolean;
  logRetention: LogRetention;
  videoTimeLocal: boolean;
};
const keys: Record<keyof Preferences, string> = {
  theme: "renamer.theme",
  language: "renamer.language",
  includeFiles: "renamer.includeFiles",
  includeFolders: "renamer.includeFolders",
  recursive: "renamer.recursive",
  logRetention: "renamer.logRetention",
  videoTimeLocal: "renamer.videoTimeLocal",
};

function readPreferences(): Preferences {
  const theme = settingsStorage.getItem(keys.theme);
  const language = settingsStorage.getItem(keys.language);
  const logRetention = settingsStorage.getItem(keys.logRetention);
  return {
    theme: theme === "light" || theme === "dark" ? theme : "system",
    language: language === "zh-CN" || language === "en" ? language : "system",
    includeFiles: settingsStorage.getItem(keys.includeFiles) !== "false",
    includeFolders: settingsStorage.getItem(keys.includeFolders) !== "false",
    recursive: settingsStorage.getItem(keys.recursive) === "true",
    logRetention: isLogRetention(logRetention) ? logRetention : "7d",
    videoTimeLocal: settingsStorage.getItem(keys.videoTimeLocal) === "true",
  };
}

function validatedPatch(input: Partial<Preferences>): Partial<Preferences> {
  const patch: Partial<Preferences> = {};
  if (["system", "light", "dark"].includes(input.theme ?? ""))
    patch.theme = input.theme;
  if (["system", "zh-CN", "en"].includes(input.language ?? ""))
    patch.language = input.language;
  if (typeof input.includeFiles === "boolean")
    patch.includeFiles = input.includeFiles;
  if (typeof input.includeFolders === "boolean")
    patch.includeFolders = input.includeFolders;
  if (typeof input.recursive === "boolean") patch.recursive = input.recursive;
  if (isLogRetention(input.logRetention))
    patch.logRetention = input.logRetention;
  if (typeof input.videoTimeLocal === "boolean")
    patch.videoTimeLocal = input.videoTimeLocal;
  return patch;
}

export function usePreferences(onError: (error: unknown) => void) {
  const [preferences, setPreferences] = useState(readPreferences);
  const applyPatch = useCallback(async (input: Partial<Preferences>) => {
    const patch = validatedPatch(input);
    await savePreferences(
      Object.fromEntries(
        (Object.keys(patch) as (keyof Preferences)[]).map((key) => [
          keys[key],
          String(patch[key]),
        ]),
      ),
    );
    setPreferences(readPreferences());
  }, []);

  const updatePreferences = useCallback(
    (patch: Partial<Preferences>) => {
      try {
        void applyPatch(patch).catch((error) =>
          onError({
            code: "settingsSave",
            detail: String(error?.detail ?? error),
          }),
        );
      } catch (error) {
        onError({ code: "settingsSave", detail: String(error) });
      }
    },
    [applyPatch, onError],
  );

  useEffect(() => {
    const refresh = () => setPreferences(readPreferences());
    const onStorage = (event: StorageEvent) => {
      if (
        event.storageArea === localStorage &&
        (event.key === null || Object.values(keys).includes(event.key))
      )
        refresh();
    };
    window.addEventListener("storage", onStorage);
    window.addEventListener("focus", refresh);
    window.addEventListener("languagechange", refresh);
    window.addEventListener("mrenamer-settings-changed", refresh);
    return () => {
      window.removeEventListener("storage", onStorage);
      window.removeEventListener("focus", refresh);
      window.removeEventListener("languagechange", refresh);
      window.removeEventListener("mrenamer-settings-changed", refresh);
    };
  }, []);

  useLayoutEffect(() => {
    const media = matchMedia("(prefers-color-scheme: dark)");
    const update = () =>
      document.documentElement.classList.toggle(
        "dark",
        preferences.theme === "dark" ||
          (preferences.theme === "system" && media.matches),
      );
    update();
    media.addEventListener("change", update);
    return () => media.removeEventListener("change", update);
  }, [preferences.theme]);

  useEffect(() => {
    const update = () => {
      const language =
        preferences.language === "system"
          ? navigator.language.startsWith("zh")
            ? "zh-CN"
            : "en"
          : preferences.language;
      if (i18n.language !== language)
        void i18n.changeLanguage(language).catch(onError);
    };
    update();
    window.addEventListener("languagechange", update);
    return () => window.removeEventListener("languagechange", update);
  }, [preferences.language, onError]);

  return { preferences, updatePreferences };
}
