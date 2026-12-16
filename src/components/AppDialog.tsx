import type { ComponentProps, ReactNode } from "react";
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
  size?: "default" | "sm";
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
  finalFocus,
  children,
}: Props) {
  const { t } = useTranslation();
  const close = t("close");
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent
        className={cn("app-dialog", size === "sm" && "app-dialog-sm")}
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
        <div className="app-dialog-body">
          {description && (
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
