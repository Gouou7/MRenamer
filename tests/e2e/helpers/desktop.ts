import type { Page } from "@playwright/test";
import variables from "../../../src/lib/variables.json" with { type: "json" };
export async function addFiles(page: Page) {
  await page.getByRole("menuitem", { name: "文件", exact: true }).click();
  await page
    .getByRole("menuitem", { name: "添加重命名文件", exact: true })
    .click();
}
export async function openSettings(page: Page, chinese = true) {
  await page
    .getByRole("menuitem", { name: chinese ? "编辑" : "Edit", exact: true })
    .click();
  await page
    .getByRole("menuitem", { name: chinese ? "设置" : "Settings", exact: true })
    .click();
  await page
    .getByRole("dialog", { name: chinese ? "设置" : "Settings", exact: true })
    .waitFor();
  return page;
}
export async function mockDesktop(
  page: Page,
  count: number,
  platform = "Win32",
) {
  await page.context().addInitScript(
    ({ count, variables, platform }) => {
      Object.defineProperty(navigator, "platform", { value: platform });
      const win = window as unknown as Record<string, any>;
      win.isTauri = true;
      win.__previewCalls = [];
      win.__dialogCalls = [];
      win.__closeCalls = 0;
      win.__destroyCalls = 0;
      win.__windowCalls = [];
      win.__maximized = false;
      win.__accentColor = null;
      win.__clipboardText = "";
      win.__clipboardCalls = [];
      win.__previewRequests = [];
      win.__settingsOpenCalls = 0;
      win.__scanCalls = [];
      win.__historyEntries = [];
      win.__renameLogStatus = { available: false, issue: null };
      win.__openLogCalls = 0;
      win.__undoCalls = [];
      win.__executeCalls = [];
      win.__clearHistoryCalls = [];
      let entries = Array.from({ length: count }, (_, i) => ({
        id: `file-${i}`,
        path: `/fixtures/image${i}.png`,
        name: `image${i}.png`,
        kind: "file",
        error: null,
        fingerprint: null,
      }));
      const plans = new Map<string, any>();
      const originals = new Map<string, typeof entries>();
      let callback = 0;
      const callbacks = new Map<number, (event: any) => void>();
      const listeners = new Map<number, { event: string; handler: number }>();
      const emitWindowEvent = (event: string, payload: unknown) => {
        return Promise.all(
          [...listeners.values()]
            .filter((listener) => listener.event === event)
            .map((listener) =>
              callbacks.get(listener.handler)?.({ event, payload, id: 0 }),
            ),
        );
      };
      win.__emitWindowEvent = emitWindowEvent;
      const setLogAvailable = (available: boolean) => {
        win.__renameLogStatus = { available, issue: null };
        void emitWindowEvent("rename-log-status", win.__renameLogStatus);
      };
      const recordRename = () => {
        const data = JSON.parse(
          localStorage.getItem("__mockNativeConfiguration") ?? "{}",
        );
        if (data.settings?.["renamer.logRetention"] !== "off")
          setLogAvailable(true);
      };
      win.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} };
      win.__TAURI_INTERNALS__ = {
        metadata: {
          currentWindow: {
            label: "main",
          },
          currentWebview: {
            label: "main",
          },
        },
        transformCallback: (handler: (event: any) => void) => {
          const id = ++callback;
          callbacks.set(id, handler);
          return id;
        },
        unregisterCallback: (id: number) => {
          callbacks.delete(id);
        },
        invoke: async (command: string, args: any) => {
          if (command === "load_configuration") {
            if (win.__configurationLoadError)
              throw win.__configurationLoadError;
            const existing = localStorage.getItem("__mockNativeConfiguration");
            const data = existing
              ? JSON.parse(existing)
              : {
                  settings: Object.fromEntries(
                    Object.entries(args.legacy).filter(([key]) =>
                      key.startsWith("renamer."),
                    ),
                  ),
                  uiState: Object.fromEntries(
                    Object.entries(args.legacy).filter(
                      ([key]) =>
                        key.startsWith("react-resizable-panels:") ||
                        key === "mrenamer.sidebar-widths",
                    ),
                  ),
                  issues: [],
                };
            localStorage.setItem(
              "__mockNativeConfiguration",
              JSON.stringify(data),
            );
            return data;
          }
          if (command === "save_configuration") {
            if (win.__configurationSaveDelay)
              await new Promise((resolve) =>
                setTimeout(resolve, win.__configurationSaveDelay),
              );
            if (win.__configurationSaveError)
              throw win.__configurationSaveError;
            const data = JSON.parse(
              localStorage.getItem("__mockNativeConfiguration")!,
            );
            const values = args.reset
              ? args.group === "settings"
                ? {
                    "renamer.theme": "system",
                    "renamer.language": "system",
                    "renamer.includeFiles": "true",
                    "renamer.includeFolders": "true",
                    "renamer.recursive": "false",
                    "renamer.logRetention": "7d",
                    "renamer.videoTimeLocal": "false",
                  }
                : {}
              : data[args.group];
            for (const [key, value] of Object.entries(args.changes)) {
              if (value === null) delete values[key];
              else values[key] = value;
            }
            data[args.group] = values;
            localStorage.setItem(
              "__mockNativeConfiguration",
              JSON.stringify(data),
            );
            if (
              args.group === "settings" &&
              values["renamer.logRetention"] === "off"
            )
              setLogAvailable(false);
            return values;
          }
          if (
            [
              "plugin:window|start_dragging",
              "plugin:window|minimize",
              "plugin:window|toggle_maximize",
            ].includes(command)
          ) {
            win.__windowCalls.push(command);
            if (win.__windowError) throw new Error("Window operation failed");
            if (command.endsWith("toggle_maximize")) {
              win.__maximized = !win.__maximized;
              emitWindowEvent("tauri://resize", {
                width: innerWidth,
                height: innerHeight,
              });
            }
            return null;
          }
          if (command === "plugin:window|is_maximized") return win.__maximized;
          if (command === "open_settings") {
            win.__settingsOpenCalls++;
            throw new Error("Settings must open inside the main window");
          }
          if (command === "plugin:window|set_title") return null;
          if (command === "plugin:event|emit") return null;
          if (command === "list_variables") return variables;
          if (command === "validate_template") {
            const input = String(args.input ?? "");
            const known = new Set(
              variables.map((v: { name: string }) => v.name.toLowerCase()),
            );
            const tokens: {
              start: number;
              end: number;
              kind: "variable" | "escape" | "error";
            }[] = [];
            let firstError: {
              code: string;
              detail: string;
              params: Record<string, string>;
            } | null = null;
            let i = 0;
            while (i < input.length) {
              const ch = input[i];
              if ((ch === "<" || ch === ">") && input[i + 1] === ch) {
                tokens.push({ start: i, end: i + 2, kind: "escape" });
                i += 2;
              } else if (ch === "<") {
                const close = input.indexOf(">", i + 1);
                if (close === -1) {
                  tokens.push({ start: i, end: input.length, kind: "error" });
                  if (!firstError) {
                    firstError = {
                      code: "invalidRule",
                      detail: "templateSyntax",
                      params: {
                        variable: "",
                        start: String(i),
                        end: String(input.length),
                      },
                    };
                  }
                  break;
                }
                const inner = input.slice(i + 1, close);
                const colon = inner.indexOf(":");
                const name = colon === -1 ? inner : inner.slice(0, colon);
                const ok =
                  /^[a-zA-Z0-9]+$/.test(name) && known.has(name.toLowerCase());
                tokens.push({
                  start: i,
                  end: close + 1,
                  kind: ok ? "variable" : "error",
                });
                if (!ok && !firstError) {
                  firstError = {
                    code: "invalidRule",
                    detail: "unknownVariable",
                    params: {
                      variable: name,
                      start: String(i),
                      end: String(close + 1),
                    },
                  };
                }
                i = close + 1;
              } else if (ch === ">") {
                tokens.push({ start: i, end: i + 1, kind: "error" });
                if (!firstError) {
                  firstError = {
                    code: "invalidRule",
                    detail: "templateSyntax",
                    params: {
                      variable: "",
                      start: String(i),
                      end: String(i + 1),
                    },
                  };
                }
                i += 1;
              } else {
                i += 1;
              }
            }
            return {
              valid: firstError === null,
              tokens,
              error: firstError,
            };
          }
          if (command.startsWith("plugin:clipboard-manager|")) {
            win.__clipboardCalls.push(command);
            if (win.__clipboardError) throw new Error("Clipboard unavailable");
            if (win.__clipboardDelay)
              await new Promise((resolve) =>
                setTimeout(resolve, win.__clipboardDelay),
              );
            if (command.endsWith("read_text")) return win.__clipboardText;
            win.__clipboardText = args.text;
            return null;
          }
          if (command === "system_accent_color") {
            if (win.__accentUnavailable) throw new Error("Color unavailable");
            return win.__accentColor;
          }
          if (command === "list_history")
            return {
              entries: win.__historyEntries,
              recoveryIssue: win.__recoveryIssue ?? null,
            };
          if (command === "get_rename_log_status") return win.__renameLogStatus;
          if (command === "open_rename_log") {
            win.__openLogCalls++;
            if (win.__openLogError) throw win.__openLogError;
            return null;
          }
          if (command === "clear_history") {
            win.__clearHistoryCalls.push(args.operationId);
            if (win.__clearHistoryDelay)
              await new Promise((resolve) =>
                setTimeout(resolve, win.__clearHistoryDelay),
              );
            if (win.__clearHistoryError) throw win.__clearHistoryError;
            win.__historyEntries = win.__historyEntries.filter(
              (entry: any) =>
                !["completed", "undone", "rolledBack"].includes(entry.status) ||
                (args.operationId !== null && entry.id !== args.operationId),
            );
            return null;
          }
          if (command === "undo_rename") {
            win.__undoCalls.push(args.operationId);
            if (win.__undoError)
              throw { code: "undoConflict", detail: "fixture" };
            const operation = win.__historyEntries.find(
              (entry: any) => entry.id === args.operationId,
            );
            operation.status = "undone";
            entries = originals.get(args.operationId) ?? entries;
            recordRename();
            return operation;
          }
          if (command === "execute_rename") {
            win.__executeCalls.push(args.planId);
            if (win.__executeDelay)
              await new Promise((resolve) =>
                setTimeout(resolve, win.__executeDelay),
              );
            const plan = plans.get(args.planId);
            if (!plan) throw { code: "stalePlan", detail: "fixture" };
            plans.delete(args.planId);
            const failedRow = win.__executeFailedRow;
            const operation = {
              id: `operation-${win.__executeCalls.length}`,
              created: Math.floor(Date.now() / 1000),
              status: "completed",
              count: plan.changes - (failedRow === undefined ? 0 : 1),
              detail:
                failedRow === undefined ? "" : "fixture sharing violation",
              pendingPaths: [],
            };
            if (win.__executeError) {
              if (win.__executeError.code === "recoveryRequired")
                win.__historyEntries.unshift({
                  ...operation,
                  status: "recoveryNeeded",
                  detail: "fixture",
                });
              throw win.__executeError;
            }
            originals.set(operation.id, entries);
            // Reuse the backend fixture's returned plan; do not calculate rules here.
            entries = plan.rows.map((row: any, index: number) => {
              const entry = entries.find((entry) => entry.id === row.id);
              return index === failedRow
                ? entry
                : {
                    ...entry,
                    id: row.targetPath,
                    path: row.targetPath,
                    name: row.newName,
                  };
            });
            win.__historyEntries.unshift(operation);
            win.__executed = true;
            recordRename();
            return {
              operation,
              paths: plan.rows.flatMap((row: any, index: number) =>
                row.error ? [] : [entries[index].path],
              ),
            };
          }
          if (command === "plugin:event|listen") {
            const id = ++callback;
            listeners.set(id, { event: args.event, handler: args.handler });
            return id;
          }
          if (command === "plugin:event|unlisten") {
            listeners.delete(args.eventId);
            return null;
          }
          if (command === "plugin:dialog|open") {
            win.__dialogCalls.push(args.options);
            return ["/fixtures"];
          }
          if (command === "list_presets") {
            return { entries: [], issues: [] };
          }
          if (
            command === "scan_entries" ||
            command === "scan_folder_contents"
          ) {
            win.__scanCalls.push({ command, ...args });
            if (win.__executed && win.__rescanError) throw win.__rescanError;
            return entries;
          }
          if (command === "plugin:window|close") {
            win.__closeCalls++;
            return null;
          }
          if (command === "plugin:window|destroy") {
            win.__destroyCalls++;
            return null;
          }
          if (command === "preview_rename") {
            win.__previewRequests.push(args);
            if (win.__forcedPreviewError) throw win.__forcedPreviewError;
            const start = args.rules.find(
              (r: any) => r.config.type === "number",
            )?.config.start;
            win.__previewCalls.push(start);
            if (start === 1 && win.__firstPreviewGate)
              await win.__firstPreviewGate;
            const selected = new Set(args.selected);
            const plan = {
              id: `plan-${args.revision}`,
              revision: args.revision,
              changes: start ? selected.size : 0,
              conflicts: 0,
              rows: args.ids.map((id: string) => {
                const e = entries.find((entry) => entry.id === id)!;
                const changed = !!start && selected.has(id);
                return {
                  id,
                  originalPath: e.path,
                  targetPath: changed ? `/fixtures/${start}_${e.name}` : e.path,
                  originalName: e.name,
                  newName: changed ? `${start}_${e.name}` : e.name,
                  kind: "file",
                  selected: selected.has(id),
                  status: changed ? "changed" : "unchanged",
                  error: null,
                };
              }),
            };
            plans.set(plan.id, plan);
            return plan;
          }
          throw new Error(`Unexpected command ${command}`);
        },
      };
    },
    { count, variables, platform },
  );
}
