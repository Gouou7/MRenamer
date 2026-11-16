import React from "react";
import ReactDOM from "react-dom/client";
import { isTauri } from "@tauri-apps/api/core";
import "./index.css";
import App from "./App";
import i18n from "./lib/i18n";
import { initializeConfiguration, settingsStorage } from "./lib/configuration";

const reportStartup: React.ProfilerOnRenderCallback = (
  _id,
  phase,
  _actualDuration,
  _baseDuration,
  _startTime,
  commitTime,
) => {
  if (phase !== "mount") return;
  const report = () => {
    const [navigation] = performance.getEntriesByType(
      "navigation",
    ) as PerformanceNavigationTiming[];
    if (!navigation) return;
    console.info("[MRenamer startup]", {
      viteResponseMs: Math.round(navigation.responseStart),
      webviewLoadedMs: Math.round(navigation.domComplete),
      reactMountedMs: Math.round(commitTime),
    });
  };
  if (document.readyState === "complete") report();
  else window.addEventListener("load", report, { once: true });
};

async function start() {
  if (isTauri()) {
    document.addEventListener("contextmenu", (event) => {
      const target = event.target;
      if (
        target instanceof HTMLElement &&
        (target.isContentEditable ||
          target.matches("input, textarea") ||
          getComputedStyle(target).userSelect === "text")
      ) {
        return;
      }
      event.preventDefault();
    });
  }
  await initializeConfiguration();
  const theme = settingsStorage.getItem("renamer.theme");
  document.documentElement.classList.toggle(
    "dark",
    theme === "dark" ||
      ((theme === null || theme === "system") &&
        matchMedia("(prefers-color-scheme: dark)").matches),
  );
  const language = settingsStorage.getItem("renamer.language");
  await i18n.changeLanguage(
    language === "zh-CN" || language === "en"
      ? language
      : navigator.language.startsWith("zh")
        ? "zh-CN"
        : "en",
  );
  const app = (
    <React.StrictMode>
      <App />
    </React.StrictMode>
  );
  ReactDOM.createRoot(document.getElementById("root")!).render(
    import.meta.env.DEV && isTauri() ? (
      <React.Profiler id="MRenamer" onRender={reportStartup}>
        {app}
      </React.Profiler>
    ) : (
      app
    ),
  );
}
void start();
