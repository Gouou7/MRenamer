import { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Check, Info, LoaderCircle, TriangleAlert } from "lucide-react";
import { cn } from "cn";
import { Button } from "@/components/ui/button";
import { Progress as ProgressBar } from "@/components/ui/progress";
import { AppDialog } from "@/components/AppDialog";
import type { Progress } from "@/lib/types";

type Props = {
  total: number;
  changes: number;
  conflicts: number;
  busy: boolean;
  pending: boolean;
  desktop: boolean;
  message: string;
  progress: Progress | null;
  error: { message: string; detail: string } | null;
  warning: { message: string; detail: string } | null;
  recovery: boolean;
  onRecover: () => void;
};
export function StatusBar(props: Props) {
  const { t } = useTranslation();
  const [detailsOpen, setDetailsOpen] = useState(false);
  const detailsTrigger = useRef<HTMLButtonElement>(null);
  const warning =
    !props.error && !props.recovery && !props.busy && !props.pending
      ? props.warning
      : null;
  const notification = props.error ?? warning;
  const text =
    props.error?.message ||
    (props.recovery
      ? t("recovery")
      : props.busy
        ? t(props.progress?.phase === "scan" ? "scan" : "busy")
        : props.pending
          ? t("refreshing")
          : [props.message, warning?.message].filter(Boolean).join(" · ") ||
            t(props.desktop ? "ready" : "browserOnly"));
  const Icon =
    notification || props.recovery
      ? TriangleAlert
      : props.busy || props.pending
        ? LoaderCircle
        : props.desktop
          ? Check
          : Info;
  return (
    <>
      <footer className="status-bar">
        <div className="status-counts">
          <span>
            {t("total")} <b>{props.total}</b>
          </span>
          <span>
            {t("changes")} <b>{props.changes}</b>
          </span>
          <span className={cn(props.conflicts > 0 && "status-count-error")}>
            {t("conflicts")} <b>{props.conflicts}</b>
          </span>
        </div>
        <div
          className={cn(
            "status-message",
            props.error && "status-error",
            (warning || (!props.error && props.recovery)) && "status-warning",
          )}
          role="status"
          aria-live="polite"
        >
          <Icon
            className={cn(
              "status-icon",
              (props.busy || props.pending) &&
                !props.error &&
                !props.recovery &&
                "animate-spin text-primary",
            )}
          />
          <span
            className={cn(
              "status-text",
              props.busy &&
                !props.error &&
                !props.recovery &&
                "text-foreground",
            )}
            title={text}
          >
            {text}
          </span>
          {props.busy && !!props.progress?.total && (
            <span className="status-fraction">
              {props.progress.done}/{props.progress.total}
            </span>
          )}
          {props.recovery && (
            <Button
              size="xs"
              variant="outline"
              disabled={props.busy}
              onClick={props.onRecover}
            >
              {t("recover")}
            </Button>
          )}
          {notification?.detail && (
            <Button
              ref={detailsTrigger}
              size="xs"
              variant="ghost"
              onClick={() => setDetailsOpen(true)}
            >
              {t("showDetails")}
            </Button>
          )}
        </div>
        <div className="status-tail">
          {props.busy && (
            <ProgressBar
              value={
                props.progress?.total
                  ? Math.min(
                      100,
                      (100 * props.progress.done) / props.progress.total,
                    )
                  : null
              }
              aria-label={t("busy")}
            />
          )}
        </div>
      </footer>
      <AppDialog
        open={detailsOpen && !!notification?.detail}
        onOpenChange={setDetailsOpen}
        title={t("showDetails")}
        description={notification?.message}
        finalFocus={detailsTrigger}
      >
        <pre className="notification-details">{notification?.detail}</pre>
      </AppDialog>
    </>
  );
}
