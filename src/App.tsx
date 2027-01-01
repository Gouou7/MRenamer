import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open } from "@tauri-apps/plugin-dialog";
import { useDefaultLayout } from "react-resizable-panels";
import type { SortingState } from "@tanstack/react-table";
import {
  TextCursorInput,
  Replace,
  Scissors,
  ListMinus,
  ListOrdered,
  MoveHorizontal,
  CaseSensitive,
  FolderOpen,
  FileText,
  Bookmark,
  Check,
  LoaderCircle,
  Minus,
  Save,
  Trash2,
  TriangleAlert,
  Undo2,
  X,
} from "lucide-react";
import { cn } from "cn";
import { Button } from "@/components/ui/button";
import { Badge } from "@/components/ui/badge";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { AppToolbar } from "@/components/AppToolbar";
import { AppDialog } from "@/components/AppDialog";
import {
  ResizablePanelGroup,
  ResizablePanel,
  ResizableHandle,
} from "@/components/ui/resizable";
import {
  Empty,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
  EmptyDescription,
} from "@/components/ui/empty";
import {
  Drawer,
  DrawerContent,
  DrawerHeader,
  DrawerTitle,
  DrawerDescription,
  DrawerClose,
} from "@/components/ui/drawer";
import { SettingsDialog } from "@/components/SettingsDialog";
import { PresetsDialog } from "@/components/PresetsDialog";
import { VariablesReference } from "@/components/VariablesReference";
import { StatusBar } from "@/components/StatusBar";
import { RuleEditor } from "@/components/RuleEditor";
import { RuleList } from "@/components/RuleList";
import { FileTable } from "@/components/FileTable";
import {
  createRule,
  ruleTypes,
  type RenameRule,
  type RuleType,
  type FileEntry,
  type RenamePlan,
  type PreviewRow,
  type HistoryEntry,
  type RenameLogStatus,
  type Progress,
} from "@/lib/types";
import { moveEntry, orderEntries } from "@/lib/order";
import { useSidebarLayout } from "@/lib/use-sidebar-layout";
import { useSystemAccent } from "@/lib/use-system-accent";
import { VariableCatalogProvider } from "@/lib/variables";
import { TemplateInsertProvider } from "@/lib/template-insert";
import { usePreferences } from "@/lib/preferences";
import type { AppError } from "@/lib/types";
import "@/lib/i18n";
import {
  layoutStorage,
  subscribeConfigurationErrors,
} from "@/lib/configuration";

const icons = {
  add: TextCursorInput,
  replace: Replace,
  remove: Scissors,
  number: ListOrdered,
  move: MoveHorizontal,
  case: CaseSensitive,
};
const canClearHistory = (entry: HistoryEntry) =>
  ["completed", "undone", "rolledBack"].includes(entry.status);
export default function App() {
  const { t, i18n } = useTranslation();
  const desktop = isTauri();
  const windowsTitlebar = desktop && navigator.platform.startsWith("Win");
  useSystemAccent(desktop);
  const [entries, setEntries] = useState<FileEntry[]>([]);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [rules, setRules] = useState<RenameRule[]>([]);
  const [active, setActive] = useState<string | null>(null);
  const [plan, setPlan] = useState<RenamePlan | null>(null);
  const [planKey, setPlanKey] = useState("");
  const [sorting, setSorting] = useState<SortingState>([
    { id: "originalName", desc: false },
  ]);
  const [busy, setBusy] = useState(false);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<AppError | null>(null);
  const [message, setMessage] = useState("");
  const [progress, setProgress] = useState<Progress | null>(null);
  const [history, setHistory] = useState<HistoryEntry[]>([]);
  const [recoveryIssue, setRecoveryIssue] = useState<AppError | null>(null);
  const [logStatus, setLogStatus] = useState<RenameLogStatus>({
    available: false,
    issue: null,
  });
  const [overlay, setOverlay] = useState<
    "history" | "settings" | "variables" | "presets" | null
  >(null);
  const [presetFocusSave, setPresetFocusSave] = useState(false);
  const historyOpen = overlay === "history";
  const revision = useRef(0);
  const nextPreview = useRef<(() => Promise<void>) | null>(null);
  const previewRunning = useRef(false);
  const locked = useRef(false);
  const loadRef = useRef<(paths: string[]) => Promise<void>>(async () => {});
  const verticalLayout = useDefaultLayout({
    id: "renamer.vertical",
    panelIds: ["rules", "files"],
    storage: layoutStorage,
    onlySaveAfterUserInteractions: true,
  });
  const horizontalLayout = useDefaultLayout({
    id: "renamer.columns.flat-v3",
    panelIds: ["library", "sequence", "configuration"],
    storage: layoutStorage,
    onlySaveAfterUserInteractions: true,
  });
  const sidebarLayout = useSidebarLayout(horizontalLayout.defaultLayout);
  const ordered = useMemo(
    () => orderEntries(entries, sorting),
    [entries, sorting],
  );
  const applicable = useMemo(
    () =>
      ordered.filter((e) => selected.has(e.id) && !e.error).map((e) => e.id),
    [ordered, selected],
  );
  const activeRule = rules.find((r) => r.id === active) ?? null;
  const recovery = history.find((h) =>
    ["recoveryNeeded", "running", "undoing"].includes(h.status),
  );
  const undoable = history.find((h) =>
    ["completed", "recoveryNeeded", "running", "undoing"].includes(h.status),
  );
  const report = useCallback((e: unknown) => {
    setError(
      typeof e === "object" && e !== null && "code" in e
        ? (e as AppError)
        : { code: "internal", detail: String(e) },
    );
  }, []);
  const refreshHistory = useCallback(async () => {
    if (!desktop) return;
    const result = await invoke<{
      entries: HistoryEntry[];
      recoveryIssue: AppError | null;
    }>("list_history");
    setHistory(result.entries);
    setRecoveryIssue(result.recoveryIssue);
  }, [desktop]);
  const refreshLogStatus = useCallback(async () => {
    if (desktop)
      setLogStatus(await invoke<RenameLogStatus>("get_rename_log_status"));
  }, [desktop]);
  const { preferences, updatePreferences } = usePreferences(report);
  useEffect(() => subscribeConfigurationErrors(report), [report]);
  const { includeFiles, includeFolders, recursive, videoTimeLocal } =
    preferences;
  const previewKey = useMemo(
    () =>
      JSON.stringify([
        ordered.map((e) => e.id),
        applicable,
        rules,
        videoTimeLocal,
      ]),
    [ordered, applicable, rules, videoTimeLocal],
  );
  useEffect(() => {
    void refreshHistory().catch(report);
  }, [refreshHistory, report]);
  useEffect(() => {
    if (!desktop) return;
    let cancelled = false;
    let cleanup: (() => void) | undefined;
    void listen<RenameLogStatus>("rename-log-status", (event) => {
      if (!cancelled) setLogStatus(event.payload);
    })
      .then((unlisten) => {
        if (cancelled) unlisten();
        else {
          cleanup = unlisten;
          void refreshLogStatus().catch(report);
        }
      })
      .catch(report);
    return () => {
      cancelled = true;
      cleanup?.();
    };
  }, [desktop, refreshLogStatus, report]);
  useEffect(() => {
    if (active && !rules.some((r) => r.id === active))
      setActive(rules[0]?.id ?? null);
  }, [rules, active]);
  useEffect(() => {
    if (!desktop) return;
    let cancelled = false;
    let cleanup: (() => void) | undefined;
    void listen<Progress>("operation-progress", (event) => {
      if (!cancelled) setProgress(event.payload);
    })
      .then((unlisten) => {
        if (cancelled) unlisten();
        else cleanup = unlisten;
      })
      .catch(report);
    return () => {
      cancelled = true;
      cleanup?.();
    };
  }, [desktop, report]);
  useEffect(() => {
    const current = ++revision.current;
    setPlan(null);
    setPlanKey("");
    setError((previous) =>
      previous && ["invalidRule", "invalidRegex"].includes(previous.code)
        ? null
        : previous,
    );
    if (!desktop || busy) {
      setPending(false);
      return;
    }
    setPending(true);
    const timer = setTimeout(async () => {
      nextPreview.current = async () => {
        if (current !== revision.current) return;
        try {
          const result = await invoke<RenamePlan>("preview_rename", {
            ids: ordered.map((e) => e.id),
            selected: applicable,
            rules,
            revision: current,
          });
          if (current !== revision.current) return;
          setPlan(result);
          setPlanKey(previewKey);
        } catch (e) {
          if (current === revision.current) report(e);
        } finally {
          if (current === revision.current) setPending(false);
        }
      };
      if (previewRunning.current) return;
      previewRunning.current = true;
      try {
        while (nextPreview.current && !locked.current) {
          const preview = nextPreview.current;
          nextPreview.current = null;
          await preview();
        }
      } finally {
        previewRunning.current = false;
      }
    }, 200);
    return () => {
      clearTimeout(timer);
      nextPreview.current = null;
      ++revision.current;
    };
  }, [ordered, applicable, rules, desktop, busy, report, previewKey]);
  const load = useCallback(
    async (paths: string[], contents = false) => {
      if (locked.current) return;
      locked.current = true;
      setBusy(true);
      setError(null);
      setMessage("");
      ++revision.current;
      try {
        const added = await invoke<FileEntry[]>(
          contents ? "scan_folder_contents" : "scan_entries",
          {
            paths,
            contents,
            recursive: contents && recursive,
            ...(contents ? { includeFiles, includeFolders } : {}),
          },
        );
        setEntries((previous) =>
          Array.from(
            new Map([...previous, ...added].map((e) => [e.id, e])).values(),
          ),
        );
        setSelected(
          (previous) =>
            new Set([
              ...previous,
              ...added.filter((e) => !e.error).map((e) => e.id),
            ]),
        );
      } catch (e) {
        report(e);
      } finally {
        locked.current = false;
        setBusy(false);
        setProgress(null);
      }
    },
    [includeFiles, includeFolders, recursive, report],
  );
  loadRef.current = load;
  useEffect(() => {
    if (!desktop) return;
    let cancelled = false;
    let cleanup: (() => void) | undefined;
    void getCurrentWebview()
      .onDragDropEvent((event) => {
        if (event.payload.type === "drop" && !cancelled)
          void loadRef.current(event.payload.paths);
      })
      .then((unlisten) => {
        if (cancelled) unlisten();
        else cleanup = unlisten;
      })
      .catch(report);
    return () => {
      cancelled = true;
      cleanup?.();
    };
  }, [desktop, report]);
  const choose = async (mode: "files" | "folders" | "contents") => {
    if (!desktop) {
      setError({ code: "desktopOnly", detail: "" });
      return;
    }
    try {
      const paths = await open({ multiple: true, directory: mode !== "files" });
      if (paths)
        await load(Array.isArray(paths) ? paths : [paths], mode === "contents");
    } catch (e) {
      report(e);
    }
  };
  const removeDisabled = busy || !selected.size;
  const clearDisabled = busy || !entries.length;
  const removeSelected = () => {
    setEntries((entries) => entries.filter((entry) => !selected.has(entry.id)));
    setSelected(new Set());
  };
  const clearFiles = () => {
    setEntries([]);
    setSelected(new Set());
  };
  const add = (type: RuleType) => {
    const rule = createRule(type);
    setRules((v) => [...v, rule]);
    setActive(rule.id);
  };
  const chooseRule = (id: string) => {
    setActive(id);
  };
  const updateRule = (rule: RenameRule) =>
    setRules((v) => v.map((r) => (r.id === rule.id ? rule : r)));
  const execute = async () => {
    if (!plan || locked.current || pending || planKey !== previewKey) return;
    const snapshot = plan;
    locked.current = true;
    setBusy(true);
    setError(null);
    setMessage("");
    try {
      const { operation, paths } = await invoke<{
        operation: HistoryEntry;
        paths: string[];
      }>("execute_rename", {
        planId: snapshot.id,
      });
      if (operation.count < snapshot.changes) {
        report({
          code: "partialRename",
          detail: operation.detail,
          params: {
            renamed: String(operation.count),
            failed: String(snapshot.changes - operation.count),
          },
        });
      } else {
        setMessage(t("completed", { count: operation.count }));
      }
      setEntries([]);
      setSelected(new Set());
      try {
        const fresh = await invoke<FileEntry[]>("scan_entries", {
          paths,
          contents: false,
          recursive: false,
        });
        setEntries(fresh);
      } catch (e) {
        report({
          code: "refreshFailed",
          detail:
            typeof e === "object" && e !== null && "detail" in e
              ? String(e.detail)
              : String(e),
        });
      }
    } catch (e) {
      report(e);
    } finally {
      await refreshHistory().catch(report);
      locked.current = false;
      setBusy(false);
      setProgress(null);
    }
  };
  const undo = async (id: string) => {
    if (locked.current) return;
    locked.current = true;
    setBusy(true);
    setError(null);
    setMessage("");
    try {
      const operation = await invoke<HistoryEntry>("undo_rename", {
        operationId: id,
      });
      setMessage(t("restored", { count: operation.count }));
      setEntries([]);
      setSelected(new Set());
    } catch (e) {
      report(e);
    } finally {
      await refreshHistory().catch(report);
      locked.current = false;
      setBusy(false);
      setProgress(null);
    }
  };
  const clearHistory = async (operationId: string | null) => {
    if (locked.current || !desktop) return;
    locked.current = true;
    setBusy(true);
    setError(null);
    setMessage("");
    try {
      await invoke("clear_history", { operationId });
      setMessage(t("historyCleared"));
    } catch (e) {
      report(e);
    } finally {
      await refreshHistory().catch(report);
      locked.current = false;
      setBusy(false);
    }
  };
  const rows = useMemo(() => {
    const byId = new Map(plan?.rows.map((r) => [r.id, r]));
    return ordered.map(
      (e) =>
        byId.get(e.id) ??
        ({
          id: e.id,
          originalPath: e.path,
          targetPath: e.path,
          originalName: e.name,
          newName: e.name,
          kind: e.kind,
          selected: selected.has(e.id),
          status: e.error ? "error" : "unchanged",
          error: e.error,
        } satisfies PreviewRow),
    );
  }, [plan, ordered, selected]);
  const samplePreview = useMemo(() => {
    const candidate =
      rows.find((r) => r.selected && !r.error && r.status === "changed") ??
      rows.find((r) => r.selected && !r.error) ??
      rows.find((r) => r.selected);
    return candidate
      ? {
          originalName: candidate.originalName,
          newName: candidate.newName,
          error: candidate.error,
        }
      : null;
  }, [rows]);
  const config = activeRule ? (
    <RuleEditor
      key={activeRule.id}
      rule={activeRule}
      onChange={updateRule}
      disabled={busy}
      samplePreview={samplePreview}
    />
  ) : null;
  const statusError = error ?? recoveryIssue;
  const errorLabel = statusError
    ? t(`errors.${statusError.code}`, {
        ...statusError.params,
        defaultValue: t("errors.internal"),
      })
    : "";
  const detailLabel =
    error?.code === "invalidRule"
      ? t(`errors.${error.detail}`, {
          ...error.params,
          defaultValue: errorLabel,
        })
      : errorLabel;
  return (
    <VariableCatalogProvider onError={report}>
      <TemplateInsertProvider openVariables={() => setOverlay("variables")}>
        <div className="app-shell">
          <AppToolbar
            modalOpen={overlay !== null && !historyOpen}
            historyOpen={historyOpen}
            onError={report}
            busy={busy}
            desktop={desktop}
            executeDisabled={
              !rules.some((rule) => rule.enabled) ||
              !desktop ||
              busy ||
              pending ||
              planKey !== previewKey ||
              !plan?.changes ||
              !!plan?.conflicts ||
              !!recovery ||
              !!recoveryIssue
            }
            undoDisabled={busy || !undoable || !!recoveryIssue}
            removeDisabled={removeDisabled}
            clearDisabled={clearDisabled}
            onAdd={(directory) => void choose(directory)}
            onExecute={() => void execute()}
            onUndo={() => undoable && void undo(undoable.id)}
            onRemove={removeSelected}
            onClear={clearFiles}
            onVariables={() => setOverlay("variables")}
            onSettings={() => setOverlay("settings")}
            onHistory={() => {
              if (error?.code === "renameLogOpen") setError(null);
              setOverlay("history");
              void refreshLogStatus().catch(report);
            }}
            onExit={() => {
              if (desktop && !locked.current)
                void getCurrentWindow().close().catch(report);
            }}
          />
          <main className="workspace" inert={windowsTitlebar && historyOpen}>
            <section className="workbench">
              <ResizablePanelGroup
                orientation="vertical"
                defaultLayout={verticalLayout.defaultLayout}
                onLayoutChanged={verticalLayout.onLayoutChanged}
              >
                <ResizablePanel id="rules" defaultSize="47%" minSize={180}>
                  <ResizablePanelGroup
                    id="rule-columns"
                    orientation="horizontal"
                    defaultLayout={sidebarLayout.defaultLayout}
                    onLayoutChanged={(layout, meta) => {
                      horizontalLayout.onLayoutChanged(layout, meta);
                      sidebarLayout.onLayoutChanged(layout, meta);
                    }}
                  >
                    <ResizablePanel
                      id="library"
                      defaultSize={224}
                      minSize={180}
                      maxSize={260}
                      groupResizeBehavior="preserve-pixel-size"
                    >
                      <div className="panel library-panel">
                        <div className="panel-heading">
                          <h2>{t("library")}</h2>
                        </div>
                        <div className="rule-library">
                          {ruleTypes.map((type) => {
                            const Icon = icons[type];
                            return (
                              <button
                                className="library-item"
                                key={type}
                                title={t(type)}
                                onClick={() => add(type)}
                                disabled={busy}
                              >
                                <span className="library-icon">
                                  <Icon />
                                </span>
                                <span className="library-label">
                                  <strong>{t(type)}</strong>
                                </span>
                              </button>
                            );
                          })}
                        </div>
                      </div>
                    </ResizablePanel>
                    <ResizableHandle />
                    <ResizablePanel
                      id="sequence"
                      defaultSize={300}
                      minSize={240}
                      maxSize={440}
                      groupResizeBehavior="preserve-pixel-size"
                    >
                      <div className="panel execution-panel">
                        <div className="panel-heading">
                          <h2>{t("sequence")}</h2>
                          <Badge variant="secondary">{rules.length}</Badge>
                          <div className="ml-auto flex shrink-0 items-center gap-1">
                            <Button
                              variant="secondary"
                              size="icon-xs"
                              disabled={busy || !rules.length}
                              aria-label={t("savePreset")}
                              title={t("savePreset")}
                              onClick={() => {
                                setPresetFocusSave(true);
                                setOverlay("presets");
                              }}
                            >
                              <Save />
                            </Button>
                            <Button
                              variant="secondary"
                              size="compact"
                              disabled={busy}
                              data-presets-entry
                              onClick={() => {
                                setPresetFocusSave(false);
                                setOverlay("presets");
                              }}
                            >
                              <Bookmark data-icon="inline-start" />
                              {t("presets")}
                            </Button>
                          </div>
                        </div>
                        {!!rules.length && (
                          <p className="sequence-hint">{t("rulesHint")}</p>
                        )}
                        <div className="panel-scroll">
                          {rules.length ? (
                            <RuleList
                              rules={rules}
                              active={active}
                              disabled={busy}
                              onSelect={chooseRule}
                              onChange={setRules}
                            />
                          ) : (
                            <Empty className="rule-empty">
                              <EmptyHeader>
                                <EmptyDescription>
                                  {t("noRules")}
                                </EmptyDescription>
                              </EmptyHeader>
                            </Empty>
                          )}
                        </div>
                      </div>
                    </ResizablePanel>
                    <ResizableHandle />
                    <ResizablePanel id="configuration" minSize={320}>
                      <div className="panel config-panel">
                        <div className="panel-heading">
                          <h2>
                            {activeRule
                              ? t(activeRule.config.type)
                              : t("configuration")}
                          </h2>
                        </div>
                        <div className="panel-scroll">
                          {config ?? (
                            <Empty className="rule-empty">
                              <EmptyHeader>
                                <EmptyDescription>
                                  {t("chooseRule")}
                                </EmptyDescription>
                              </EmptyHeader>
                            </Empty>
                          )}
                        </div>
                      </div>
                    </ResizablePanel>
                  </ResizablePanelGroup>
                </ResizablePanel>
                <ResizableHandle withHandle />
                <ResizablePanel id="files" defaultSize="53%" minSize={170}>
                  <div className="files-panel">
                    <div className="files-heading">
                      <div className="file-heading-main">
                        <div className="file-heading-title">
                          <h2>{t("files")}</h2>
                          <Badge variant="secondary">{entries.length}</Badge>
                          <span className="preview-label">
                            {pending ? <LoaderCircle /> : <Check />}
                            {t(pending ? "refreshing" : "preview")}
                          </span>
                        </div>
                      </div>
                      {entries.length > 0 && (
                        <div className="ml-auto flex shrink-0 items-center gap-1.5">
                          <Button
                            variant="secondary"
                            size="compact"
                            disabled={removeDisabled}
                            onClick={removeSelected}
                          >
                            <ListMinus data-icon="inline-start" />
                            {t("removeSelected")}
                          </Button>
                          <Button
                            variant="secondary"
                            size="compact"
                            disabled={clearDisabled}
                            onClick={clearFiles}
                          >
                            <Trash2 data-icon="inline-start" />
                            {t("clear")}
                          </Button>
                        </div>
                      )}
                    </div>
                    {rows.length ? (
                      <FileTable
                        rows={rows}
                        selected={selected}
                        onSelected={setSelected}
                        disabled={busy}
                        sorting={sorting}
                        onSorting={setSorting}
                        onReorder={(activeId, targetId) => {
                          if (locked.current) return;
                          const next = moveEntry(ordered, activeId, targetId);
                          if (next === ordered) return;
                          setEntries(next);
                          setSorting([]);
                        }}
                      />
                    ) : (
                      <Empty>
                        <EmptyHeader>
                          <EmptyMedia variant="icon">
                            <FolderOpen />
                          </EmptyMedia>
                          <EmptyTitle>
                            {t(entries.length ? "noMatches" : "noFiles")}
                          </EmptyTitle>
                          <EmptyDescription>{t("dropHint")}</EmptyDescription>
                        </EmptyHeader>
                      </Empty>
                    )}
                  </div>
                </ResizablePanel>
              </ResizablePanelGroup>
            </section>
            <StatusBar
              total={entries.length}
              changes={plan?.changes ?? 0}
              conflicts={plan?.conflicts ?? 0}
              busy={busy}
              pending={pending}
              desktop={desktop}
              message={message}
              progress={progress}
              error={
                statusError
                  ? {
                      message: detailLabel,
                      detail:
                        statusError.code === "invalidRule"
                          ? ""
                          : statusError.detail,
                    }
                  : null
              }
              warning={
                logStatus.issue
                  ? {
                      message: t(`errors.${logStatus.issue.code}`),
                      detail: logStatus.issue.detail,
                    }
                  : null
              }
              recovery={!!recovery && !recoveryIssue}
              onRecover={() => recovery && void undo(recovery.id)}
            />
          </main>
          <SettingsDialog
            open={overlay === "settings"}
            onOpenChange={(open) => !open && setOverlay(null)}
            preferences={preferences}
            error={
              error &&
              (error.code === "settingsSave" ||
                error.code === "layoutSave" ||
                error.code.startsWith("configuration"))
                ? error
                : logStatus.issue?.code === "renameLogCleanup"
                  ? logStatus.issue
                  : null
            }
            onChange={(patch) => {
              setError((previous) =>
                previous?.code === "settingsSave" ? null : previous,
              );
              updatePreferences(patch);
            }}
          />
          <PresetsDialog
            open={overlay === "presets"}
            focusSave={presetFocusSave}
            onOpenChange={(open) => !open && setOverlay(null)}
            rules={rules}
            disabled={busy}
            onApply={(loaded, mode, name) => {
              if (mode === "append") {
                setRules((prev) => [...prev, ...loaded]);
                setActive(loaded[0]?.id ?? null);
                setMessage(t("presetAppendedMessage", { name }));
              } else {
                setRules(loaded);
                setActive(loaded[0]?.id ?? null);
                setMessage(t("presetLoadedMessage", { name }));
              }
            }}
            onSaved={(name) => setMessage(t("presetSavedMessage", { name }))}
          />
          <AppDialog
            open={overlay === "variables"}
            onOpenChange={(open) => !open && setOverlay(null)}
            title={t("availableVariables")}
            description={t("variablesHelp")}
            finalFocus={() =>
              document.querySelector<HTMLButtonElement>("[data-settings-entry]")
            }
          >
            <VariablesReference onInserted={() => setOverlay(null)} />
          </AppDialog>
          <Drawer
            open={historyOpen}
            onOpenChange={(value) => !value && setOverlay(null)}
            // On Windows the titlebar is inside the WebView. The inert workspace
            // and the backdrop leave its close button accessible.
            modal={!windowsTitlebar}
            disablePointerDismissal={windowsTitlebar}
            showSwipeHandle
            swipeDirection="down"
          >
            <DrawerContent
              className="history-drawer"
              backdropProps={
                windowsTitlebar
                  ? {
                      className: "history-drawer-backdrop",
                      onClick: () => setOverlay(null),
                    }
                  : undefined
              }
              finalFocus={() =>
                document.querySelector<HTMLButtonElement>(
                  "[data-history-entry]",
                )
              }
            >
              <DrawerHeader>
                <div className="flex items-center justify-between gap-3">
                  <div className="min-w-0 text-left">
                    <DrawerTitle>{t("history")}</DrawerTitle>
                    <DrawerDescription className="text-xs">
                      {t("sessionHistory")}
                    </DrawerDescription>
                  </div>
                  <div className="flex shrink-0 items-center gap-2">
                    {logStatus.available && (
                      <Button
                        variant="outline"
                        size="compact"
                        onClick={() => {
                          setError((previous) =>
                            previous?.code === "renameLogOpen"
                              ? null
                              : previous,
                          );
                          void invoke("open_rename_log").catch(report);
                        }}
                      >
                        <FileText data-icon="inline-start" />
                        {t("openRenameLog")}
                      </Button>
                    )}
                    <Button
                      variant="outline"
                      size="compact"
                      disabled={busy || !history.some(canClearHistory)}
                      onClick={() => void clearHistory(null)}
                    >
                      <Trash2 data-icon="inline-start" />
                      {t("clearAllHistory")}
                    </Button>
                    <DrawerClose
                      render={
                        <Button
                          variant="secondary"
                          size="icon-xs"
                          aria-label={t("close")}
                          title={t("close")}
                        />
                      }
                    >
                      <X />
                    </DrawerClose>
                  </div>
                </div>
              </DrawerHeader>
              <div className="history-scroll">
                {statusError &&
                  [
                    "recoveryJournal",
                    "historyClear",
                    "historyProtected",
                    "renameLogOpen",
                    "renameLogRead",
                  ].includes(statusError.code) && (
                    <Alert variant="destructive" className="history-error">
                      <AlertDescription>{errorLabel}</AlertDescription>
                    </Alert>
                  )}
                {logStatus.issue && (
                  <Alert variant="destructive" className="history-error">
                    <AlertDescription>
                      {t(`errors.${logStatus.issue.code}`)}
                    </AlertDescription>
                  </Alert>
                )}
                {history.length ? (
                  <div className="history-list">
                    {history.map((entry) => {
                      const created = new Date(entry.created * 1000);
                      const deletable = canClearHistory(entry);
                      const isRecovery = entry.status === "recoveryNeeded";
                      const isCompleted = entry.status === "completed";
                      return (
                        <article
                          className={cn(
                            "history-item",
                            isRecovery && "is-recovery",
                          )}
                          key={entry.id}
                        >
                          <div className="flex items-center justify-between gap-3">
                            <div className="flex min-w-0 flex-wrap items-center gap-x-2.5 gap-y-1">
                              <Badge
                                variant={
                                  isRecovery
                                    ? "destructive"
                                    : isCompleted
                                      ? "completed"
                                      : "muted"
                                }
                              >
                                {isRecovery ? (
                                  <TriangleAlert data-icon="inline-start" />
                                ) : !isCompleted ? (
                                  <Minus data-icon="inline-start" />
                                ) : null}
                                {t(
                                  isCompleted
                                    ? "historyCompleted"
                                    : entry.status,
                                )}
                              </Badge>
                              <span className="whitespace-nowrap text-muted-foreground tabular-nums">
                                {t("historyItemCount", { count: entry.count })}
                              </span>
                              <time dateTime={created.toISOString()}>
                                {created.toLocaleString(i18n.language)}
                              </time>
                            </div>
                            <div className="flex shrink-0 items-center gap-2">
                              {entry.id === undoable?.id && (
                                <Button
                                  size="sm"
                                  disabled={busy || !!recoveryIssue}
                                  onClick={() => void undo(entry.id)}
                                >
                                  <Undo2 data-icon="inline-start" />
                                  {t(
                                    entry.status === "completed"
                                      ? "undoRename"
                                      : "recover",
                                  )}
                                </Button>
                              )}
                              <Button
                                variant="outline"
                                size="sm"
                                title={
                                  deletable
                                    ? undefined
                                    : t("errors.historyProtected")
                                }
                                disabled={busy || !deletable}
                                onClick={() => void clearHistory(entry.id)}
                              >
                                <Trash2 data-icon="inline-start" />
                                {t("clearHistoryEntry")}
                              </Button>
                            </div>
                          </div>
                          {entry.detail && (
                            <details>
                              <summary>{t("showDetails")}</summary>
                              <pre>{entry.detail}</pre>
                            </details>
                          )}
                          {!!entry.pendingPaths?.length && (
                            <details open className="history-pending-box">
                              <summary>{t("pendingObjects")}</summary>
                              <ul>
                                {entry.pendingPaths.map((path) => (
                                  <li key={path} className="break-all">
                                    {path}
                                  </li>
                                ))}
                              </ul>
                            </details>
                          )}
                        </article>
                      );
                    })}
                  </div>
                ) : (
                  <Empty>
                    <EmptyHeader>
                      <EmptyTitle>{t("noHistory")}</EmptyTitle>
                    </EmptyHeader>
                  </Empty>
                )}
              </div>
            </DrawerContent>
          </Drawer>
        </div>
      </TemplateInsertProvider>
    </VariableCatalogProvider>
  );
}
