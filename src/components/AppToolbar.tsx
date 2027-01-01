import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Check, History, LoaderCircle } from "lucide-react";
import { appVersion } from "@/lib/version";
import appLogo from "../../assets/design/MRenamer Freeform.png";
import { Button } from "@/components/ui/button";
import { Badge } from "@/components/ui/badge";
import { AppDialog } from "@/components/AppDialog";
import { WindowTitlebar } from "@/components/WindowTitlebar";
import {
  Menubar,
  MenubarMenu,
  MenubarTrigger,
  MenubarContent,
  MenubarGroup,
  MenubarItem,
  MenubarSeparator,
  MenubarShortcut,
} from "@/components/ui/menubar";

type Props = {
  busy: boolean;
  desktop: boolean;
  modalOpen: boolean;
  onError: (error: unknown) => void;
  executeDisabled: boolean;
  undoDisabled: boolean;
  removeDisabled: boolean;
  clearDisabled: boolean;
  onAdd: (mode: "files" | "folders" | "contents") => void;
  onExecute: () => void;
  onUndo: () => void;
  onRemove: () => void;
  onClear: () => void;
  onVariables: () => void;
  onSettings: () => void;
  onHistory: () => void;
  onExit: () => void;
};

export function AppToolbar(props: Props) {
  const { t } = useTranslation();
  const [aboutOpen, setAboutOpen] = useState(false);
  const isMac = navigator.platform.startsWith("Mac");
  useEffect(() => {
    if (props.modalOpen) setAboutOpen(false);
  }, [props.modalOpen]);
  const modalOpen = props.modalOpen || aboutOpen;
  return (
    <>
      <WindowTitlebar
        className="app-header"
        blocked={modalOpen}
        closeDisabled={props.busy}
        onClose={props.onExit}
        onError={props.onError}
        actions={
          <div className="header-actions">
            <Button
              variant="default"
              size="compact"
              title={t("execute")}
              disabled={props.executeDisabled}
              onClick={props.onExecute}
            >
              {props.busy ? (
                <LoaderCircle
                  className="animate-spin"
                  data-icon="inline-start"
                />
              ) : (
                <Check data-icon="inline-start" />
              )}
              {t("execute")}
            </Button>
            <Button
              variant="secondary"
              size="compact"
              onClick={props.onHistory}
              data-history-entry
            >
              <History data-icon="inline-start" />
              {t("history")}
            </Button>
          </div>
        }
      >
        <div className="header-left">
          <Menubar className="h-5 border-0 p-0" aria-label={t("mainMenu")}>
            <MenubarMenu>
              <MenubarTrigger>{t("fileMenu")}</MenubarTrigger>
              <MenubarContent>
                <MenubarGroup>
                  <MenubarItem
                    disabled={props.busy}
                    onClick={() => props.onAdd("files")}
                  >
                    {t("addFiles")}
                  </MenubarItem>
                  <MenubarItem
                    disabled={props.busy}
                    onClick={() => props.onAdd("folders")}
                  >
                    {t("addFolders")}
                  </MenubarItem>
                  <MenubarItem
                    disabled={props.busy}
                    onClick={() => props.onAdd("contents")}
                  >
                    {t("addFolderContents")}
                  </MenubarItem>
                </MenubarGroup>
                <MenubarSeparator />
                <MenubarGroup>
                  <MenubarItem
                    disabled={props.busy || !props.desktop}
                    onClick={props.onExit}
                  >
                    {t("exit")}
                  </MenubarItem>
                </MenubarGroup>
              </MenubarContent>
            </MenubarMenu>
            <MenubarMenu>
              <MenubarTrigger data-settings-entry>
                {t("editMenu")}
              </MenubarTrigger>
              <MenubarContent>
                <MenubarGroup>
                  <MenubarItem
                    disabled={props.undoDisabled}
                    onClick={props.onUndo}
                  >
                    {t("undo")}
                  </MenubarItem>
                  <MenubarItem
                    disabled={props.removeDisabled}
                    onClick={props.onRemove}
                  >
                    {t("removeSelected")}
                  </MenubarItem>
                  <MenubarItem
                    disabled={props.clearDisabled}
                    onClick={props.onClear}
                  >
                    {t("clear")}
                  </MenubarItem>
                </MenubarGroup>
                <MenubarSeparator />
                <MenubarGroup>
                  <MenubarItem onClick={props.onVariables}>
                    {t("availableVariables")}
                  </MenubarItem>
                </MenubarGroup>
                <MenubarSeparator />
                <MenubarGroup>
                  <MenubarItem
                    aria-keyshortcuts={isMac ? "Meta+," : "Control+,"}
                    onClick={props.onSettings}
                  >
                    {t("settings")}
                    <MenubarShortcut aria-hidden="true">
                      {isMac ? "⌘," : "Ctrl+,"}
                    </MenubarShortcut>
                  </MenubarItem>
                </MenubarGroup>
              </MenubarContent>
            </MenubarMenu>
            <MenubarMenu>
              <MenubarTrigger data-about-entry>{t("aboutMenu")}</MenubarTrigger>
              <MenubarContent>
                <MenubarGroup>
                  <MenubarItem onClick={() => setAboutOpen(true)}>
                    {t("aboutApp")}
                  </MenubarItem>
                </MenubarGroup>
              </MenubarContent>
            </MenubarMenu>
          </Menubar>
        </div>
      </WindowTitlebar>
      <AppDialog
        open={aboutOpen}
        onOpenChange={setAboutOpen}
        title={t("aboutApp")}
        description={t("aboutDescription")}
        hideDescription
        size="sm"
        finalFocus={() =>
          document.querySelector<HTMLButtonElement>("[data-about-entry]")
        }
      >
        <div className="flex flex-col items-center gap-3 py-2">
          <img
            src={appLogo}
            alt=""
            draggable={false}
            className="h-auto w-40 max-w-full"
          />
          <p className="text-xs text-muted-foreground">
            {t("aboutDescription")}
          </p>
          <Badge variant="secondary" className="px-2.5 text-[11px]">
            {t("version", { version: appVersion })}
          </Badge>
        </div>
      </AppDialog>
    </>
  );
}
