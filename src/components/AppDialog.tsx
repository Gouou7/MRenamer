import type { ComponentProps, ReactNode } from "react";
import { isTauri } from "@tauri-apps/api/core";
import { useTranslation } from "react-i18next";
import { X } from "lucide-react";
import { cn } from "cn";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";

type Props = {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  title: string;
  description?: string;
  hideDescription?: boolean;
  size?: "default" | "sm" | "md";
  subheaderActions?: ReactNode;
  finalFocus?: ComponentProps<typeof DialogContent>["finalFocus"];
  children: ReactNode;
};

export function AppDialog({
  open,
  onOpenChange,
  title,
  description,
  hideDescription,
  size = "default",
  subheaderActions,
  finalFocus,
  children,
}: Props) {
  const { t } = useTranslation();
  const close = t("close");
  const windowsTitlebar = isTauri() && navigator.platform.startsWith("Win");
  return (
    // Keep focus inside the dialog while letting the close button receive clicks.
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      modal={windowsTitlebar ? "trap-focus" : true}
    >
      <DialogContent
        className={cn(
          "app-dialog",
          size === "sm" && "app-dialog-sm",
          size === "md" && "app-dialog-md",
        )}
        overlayClassName={windowsTitlebar ? "app-dialog-overlay" : undefined}
        showCloseButton={false}
        finalFocus={finalFocus}
      >
        <DialogHeader className="app-dialog-header">
          <DialogTitle>{title}</DialogTitle>
          <DialogClose
            render={
              <Button
                variant="secondary"
                size="icon-xs"
                aria-label={close}
                title={close}
              />
            }
          >
            <X />
          </DialogClose>
        </DialogHeader>
        {subheaderActions && (
          <div className="app-dialog-subheader">
            {description && (
              <DialogDescription
                className={hideDescription ? "sr-only" : undefined}
              >
                {description}
              </DialogDescription>
            )}
            <div className="flex shrink-0 items-center gap-2">
              {subheaderActions}
            </div>
          </div>
        )}
        <div className="app-dialog-body">
          {!subheaderActions && description && (
            <DialogDescription
              className={hideDescription ? "sr-only" : undefined}
            >
              {description}
            </DialogDescription>
          )}
          {children}
        </div>
      </DialogContent>
    </Dialog>
  );
}
