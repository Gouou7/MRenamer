import { useTranslation } from "react-i18next";
import {
  FileText,
  History,
  Minus,
  Trash2,
  TriangleAlert,
  Undo2,
} from "lucide-react";
import { cn } from "cn";
import { AppDialog } from "@/components/AppDialog";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@/components/ui/empty";
import type { AppError, HistoryEntry, RenameLogStatus } from "@/lib/types";

const canClearHistory = (entry: HistoryEntry) =>
  ["completed", "undone", "rolledBack"].includes(entry.status);

type Props = {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  history: HistoryEntry[];
  undoableId?: string;
  busy: boolean;
  recoveryIssue: AppError | null;
  statusError: AppError | null;
  errorLabel: string;
  logStatus: RenameLogStatus;
  onOpenLog: () => void;
  onUndo: (id: string) => void;
  onClear: (id: string | null) => void;
};

export function HistoryDialog({
  open,
  onOpenChange,
  history,
  undoableId,
  busy,
  recoveryIssue,
  statusError,
  errorLabel,
  logStatus,
  onOpenLog,
  onUndo,
  onClear,
}: Props) {
  const { t, i18n } = useTranslation();
  return (
    <AppDialog
      open={open}
      onOpenChange={onOpenChange}
      size="md"
      title={t("history")}
      description={t("sessionHistory")}
      finalFocus={() =>
        document.querySelector<HTMLButtonElement>("[data-history-entry]")
      }
      subheaderActions={
        <>
          {logStatus.available && (
            <Button variant="outline" size="compact" onClick={onOpenLog}>
              <FileText data-icon="inline-start" />
              {t("openRenameLog")}
            </Button>
          )}
          <Button
            variant="outline"
            size="compact"
            disabled={busy || !history.some(canClearHistory)}
            onClick={() => onClear(null)}
          >
            <Trash2 data-icon="inline-start" />
            {t("clearAllHistory")}
          </Button>
        </>
      }
    >
      {statusError &&
        [
          "recoveryJournal",
          "historyClear",
          "historyProtected",
          "renameLogOpen",
          "renameLogRead",
        ].includes(statusError.code) && (
          <Alert variant="destructive">
            <AlertDescription>{errorLabel}</AlertDescription>
          </Alert>
        )}
      {logStatus.issue && (
        <Alert variant="destructive">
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
                className={cn("history-item", isRecovery && "is-recovery")}
                key={entry.id}
              >
                <div className="flex items-center justify-between gap-2">
                  <div className="flex min-w-0 items-center gap-2">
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
                      {t(isCompleted ? "historyCompleted" : entry.status)}
                    </Badge>
                    <span className="whitespace-nowrap text-xs text-muted-foreground tabular-nums">
                      {t("historyItemCount", { count: entry.count })}
                    </span>
                  </div>
                  <time
                    dateTime={created.toISOString()}
                    className="shrink-0 text-[11px] text-muted-foreground tabular-nums"
                  >
                    {created.toLocaleString(i18n.language)}
                  </time>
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
                <div className="flex items-center justify-end gap-1.5">
                  {entry.id === undoableId && (
                    <Button
                      size="compact"
                      disabled={busy || !!recoveryIssue}
                      onClick={() => onUndo(entry.id)}
                    >
                      <Undo2 data-icon="inline-start" />
                      {t(
                        entry.status === "completed" ? "undoRename" : "recover",
                      )}
                    </Button>
                  )}
                  <Button
                    variant="outline"
                    size="compact"
                    title={deletable ? undefined : t("errors.historyProtected")}
                    disabled={busy || !deletable}
                    onClick={() => onClear(entry.id)}
                  >
                    <Trash2 data-icon="inline-start" />
                    {t("clearHistoryEntry")}
                  </Button>
                </div>
              </article>
            );
          })}
        </div>
      ) : (
        <Empty className="history-empty">
          <EmptyHeader>
            <EmptyMedia variant="icon">
              <History />
            </EmptyMedia>
            <EmptyTitle>{t("noHistory")}</EmptyTitle>
            <EmptyDescription>{t("noHistoryHint")}</EmptyDescription>
          </EmptyHeader>
        </Empty>
      )}
    </AppDialog>
  );
}
