import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Check, Plus, Save, Trash2 } from "lucide-react";
import { AppDialog } from "@/components/AppDialog";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Empty, EmptyDescription, EmptyHeader } from "@/components/ui/empty";
import {
  Field,
  FieldDescription,
  FieldGroup,
  FieldLabel,
} from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import { Separator } from "@/components/ui/separator";
import {
  deletePreset,
  listPresets,
  loadPreset,
  savePreset,
} from "@/lib/presets";
import type {
  AppError,
  PresetIssue,
  PresetSummary,
  RenameRule,
} from "@/lib/types";

type Props = {
  open: boolean;
  focusSave: boolean;
  onOpenChange: (open: boolean) => void;
  rules: RenameRule[];
  disabled: boolean;
  onApply: (
    loaded: RenameRule[],
    mode: "replace" | "append",
    name: string,
  ) => void;
  onSaved: (name: string) => void;
};

function toAppError(error: unknown, fallbackCode: string): AppError {
  if (typeof error === "object" && error !== null && "code" in error) {
    return error as AppError;
  }
  return { code: fallbackCode, detail: String(error) };
}

export function PresetsDialog({
  open,
  focusSave,
  onOpenChange,
  rules,
  disabled,
  onApply,
  onSaved,
}: Props) {
  const { t, i18n } = useTranslation();
  const [entries, setEntries] = useState<PresetSummary[]>([]);
  const [issues, setIssues] = useState<PresetIssue[]>([]);
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<AppError | null>(null);
  const [overwriteTarget, setOverwriteTarget] = useState<string | null>(null);
  const [confirmDelete, setConfirmDelete] = useState<string | null>(null);
  const nameInput = useRef<HTMLInputElement>(null);

  const refresh = useCallback(async () => {
    try {
      const list = await listPresets();
      setEntries(list.entries);
      setIssues(list.issues);
    } catch (e) {
      setError(toAppError(e, "presetRead"));
    }
  }, []);

  useEffect(() => {
    if (!open) return;
    setError(null);
    setOverwriteTarget(null);
    setConfirmDelete(null);
    void refresh();
    if (focusSave && rules.length > 0) {
      requestAnimationFrame(() => nameInput.current?.focus());
    }
  }, [open, focusSave, rules.length, refresh]);

  const translateError = (err: AppError) => {
    const base = t(`errors.${err.code}`, {
      ...err.params,
      defaultValue: t("errors.internal"),
    });
    if (err.code === "invalidRule" && err.detail) {
      return t(`errors.${err.detail}`, {
        ...err.params,
        defaultValue: base,
      });
    }
    return base;
  };

  const handleSave = async (overwrite: boolean) => {
    if (disabled || busy || !rules.length) return;
    setBusy(true);
    setError(null);
    try {
      const saved = await savePreset(name, rules, overwrite);
      setName("");
      setOverwriteTarget(null);
      await refresh();
      onSaved(saved.name);
    } catch (e) {
      const appError = toAppError(e, "presetSave");
      if (appError.code === "presetExists" && !overwrite) {
        setOverwriteTarget(appError.params?.name ?? name.trim());
      } else {
        setOverwriteTarget(null);
        setError(appError);
      }
    } finally {
      setBusy(false);
    }
  };

  const handleLoad = async (presetName: string, mode: "replace" | "append") => {
    if (disabled || busy) return;
    setBusy(true);
    setError(null);
    try {
      const detail = await loadPreset(presetName);
      onApply(detail.rules, mode, detail.name);
      onOpenChange(false);
    } catch (e) {
      setError(toAppError(e, "presetRead"));
    } finally {
      setBusy(false);
    }
  };

  const handleDelete = async (presetName: string) => {
    if (disabled || busy) return;
    setBusy(true);
    setError(null);
    try {
      await deletePreset(presetName);
      setConfirmDelete(null);
      if (overwriteTarget?.toLowerCase() === presetName.toLowerCase()) {
        setOverwriteTarget(null);
      }
      await refresh();
    } catch (e) {
      setError(toAppError(e, "presetDelete"));
    } finally {
      setBusy(false);
    }
  };

  return (
    <AppDialog
      open={open}
      onOpenChange={onOpenChange}
      title={t("presetsTitle")}
      description={t("presetsDescription")}
      hideDescription
      finalFocus={() =>
        document.querySelector<HTMLButtonElement>("[data-presets-entry]")
      }
    >
      {error && (
        <Alert variant="destructive">
          <AlertDescription>
            <p>{translateError(error)}</p>
            {error.detail && error.code !== "invalidRule" && (
              <details className="mt-1 text-[11px]">
                <summary className="cursor-pointer">{t("showDetails")}</summary>
                <pre className="notification-details mt-1">{error.detail}</pre>
              </details>
            )}
          </AlertDescription>
        </Alert>
      )}
      <section
        className="flex flex-col gap-2.5"
        aria-label={t("saveCurrentRules")}
      >
        <h3 className="text-xs font-medium text-muted-foreground">
          {t("saveCurrentRules")}
        </h3>
        {rules.length > 0 ? (
          <form
            onSubmit={(event) => {
              event.preventDefault();
              void handleSave(false);
            }}
          >
            <FieldGroup>
              <Field data-invalid={error?.code === "presetNameInvalid"}>
                <FieldLabel htmlFor="preset-name-input" className="sr-only">
                  {t("presetNameLabel")}
                </FieldLabel>
                <div className="flex items-center gap-2">
                  <Input
                    id="preset-name-input"
                    ref={nameInput}
                    value={name}
                    placeholder={t("presetNamePlaceholder")}
                    disabled={disabled || busy}
                    aria-invalid={error?.code === "presetNameInvalid"}
                    onChange={(event) => {
                      setName(event.target.value);
                      setOverwriteTarget(null);
                      if (error?.code === "presetNameInvalid") setError(null);
                    }}
                  />
                  <Button
                    type="submit"
                    size="sm"
                    disabled={disabled || busy || !name.trim()}
                  >
                    <Save data-icon="inline-start" />
                    {t("savePreset")}
                  </Button>
                </div>
                <FieldDescription>
                  {t("presetSaveHint", { count: rules.length })}
                </FieldDescription>
              </Field>
            </FieldGroup>
            {overwriteTarget && (
              <div className="mt-2.5 flex items-center justify-between gap-2 rounded-md border border-primary/40 bg-primary-soft px-2.5 py-2 text-xs">
                <span className="min-w-0 truncate text-foreground">
                  {t("presetOverwritePrompt", { name: overwriteTarget })}
                </span>
                <div className="flex shrink-0 items-center gap-1.5">
                  <Button
                    type="button"
                    size="xs"
                    disabled={disabled || busy}
                    onClick={() => void handleSave(true)}
                  >
                    {t("presetOverwriteConfirm")}
                  </Button>
                  <Button
                    type="button"
                    size="xs"
                    variant="ghost"
                    disabled={busy}
                    onClick={() => setOverwriteTarget(null)}
                  >
                    {t("cancel")}
                  </Button>
                </div>
              </div>
            )}
          </form>
        ) : (
          <p className="text-xs text-muted-foreground">
            {t("presetSaveEmptyHint")}
          </p>
        )}
      </section>
      <Separator />
      <section
        className="flex flex-col gap-2.5"
        aria-label={t("presetSavedList")}
      >
        <div className="flex items-center gap-2">
          <h3 className="text-xs font-medium text-muted-foreground">
            {t("presetSavedList")}
          </h3>
          <Badge variant="secondary">{entries.length}</Badge>
        </div>
        {entries.length > 0 ? (
          <div className="flex flex-col gap-2">
            {entries.map((entry) => {
              const updated = new Date(entry.updatedAt * 1000);
              const deleting = confirmDelete === entry.name;
              return (
                <article
                  key={entry.name}
                  className="preset-card"
                  data-testid="preset-card"
                >
                  <div className="flex items-center gap-2">
                    <span
                      className="min-w-0 truncate text-xs font-medium text-foreground"
                      title={entry.name}
                    >
                      {entry.name}
                    </span>
                    <Badge variant="secondary">
                      {t("historyItemCount", { count: entry.ruleCount })}
                    </Badge>
                    <time
                      dateTime={updated.toISOString()}
                      className="ml-auto shrink-0 text-[11px] text-muted-foreground tabular-nums"
                    >
                      {updated.toLocaleDateString(i18n.language)}
                    </time>
                  </div>
                  <div className="flex flex-wrap gap-1">
                    {entry.ruleTypes.map((type, index) => (
                      <span
                        key={`${entry.name}-${index}`}
                        className="preset-step"
                      >
                        {String(index + 1).padStart(2, "0")} {t(type)}
                      </span>
                    ))}
                  </div>
                  <div className="flex items-center justify-end gap-1.5">
                    {deleting ? (
                      <>
                        <Button
                          type="button"
                          size="xs"
                          variant="destructive"
                          disabled={disabled || busy}
                          onClick={() => void handleDelete(entry.name)}
                        >
                          {t("presetDeleteConfirm")}
                        </Button>
                        <Button
                          type="button"
                          size="xs"
                          variant="ghost"
                          disabled={busy}
                          onClick={() => setConfirmDelete(null)}
                        >
                          {t("cancel")}
                        </Button>
                      </>
                    ) : (
                      <>
                        <Button
                          type="button"
                          size="xs"
                          disabled={disabled || busy}
                          onClick={() => void handleLoad(entry.name, "replace")}
                        >
                          <Check data-icon="inline-start" />
                          {t("presetLoad")}
                        </Button>
                        {rules.length > 0 && (
                          <Button
                            type="button"
                            size="xs"
                            variant="outline"
                            disabled={disabled || busy}
                            onClick={() =>
                              void handleLoad(entry.name, "append")
                            }
                          >
                            <Plus data-icon="inline-start" />
                            {t("presetAppend")}
                          </Button>
                        )}
                        <Button
                          type="button"
                          size="icon-xs"
                          variant="ghost"
                          disabled={disabled || busy}
                          aria-label={t("presetDelete")}
                          title={t("presetDelete")}
                          onClick={() => setConfirmDelete(entry.name)}
                        >
                          <Trash2 />
                        </Button>
                      </>
                    )}
                  </div>
                </article>
              );
            })}
          </div>
        ) : (
          <Empty className="py-6">
            <EmptyHeader>
              <EmptyDescription>{t("noPresets")}</EmptyDescription>
            </EmptyHeader>
          </Empty>
        )}
        {issues.length > 0 && (
          <Alert variant="destructive">
            <AlertDescription>
              <p>{t("presetIssuesWarning")}</p>
              <ul className="mt-1 list-disc pl-4 text-[11px]">
                {issues.map((issue) => (
                  <li key={issue.fileName}>
                    {issue.fileName}: {translateError(issue.error)}
                  </li>
                ))}
              </ul>
            </AlertDescription>
          </Alert>
        )}
      </section>
    </AppDialog>
  );
}
