import { useTranslation } from "react-i18next";
import { Film, FolderPlus, History, Settings2 } from "lucide-react";
import { AppDialog } from "@/components/AppDialog";
import {
  FieldGroup,
  Field,
  FieldDescription,
  FieldLabel,
  FieldSet,
  FieldLegend,
} from "@/components/ui/field";
import { Checkbox } from "@/components/ui/checkbox";
import {
  NativeSelect,
  NativeSelectOption,
} from "@/components/ui/native-select";
import { Switch } from "@/components/ui/switch";
import { logRetentionOptions, type Preferences } from "@/lib/preferences";
import type { AppError } from "@/lib/types";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Separator } from "@/components/ui/separator";

type Props = {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  preferences: Preferences;
  onChange: (patch: Partial<Preferences>) => void;
  error: AppError | null;
};

export function SettingsDialog({
  open,
  onOpenChange,
  preferences,
  onChange,
  error,
}: Props) {
  const { t } = useTranslation();
  return (
    <AppDialog
      open={open}
      onOpenChange={onOpenChange}
      title={t("settings")}
      description={t("settingsDescription")}
      hideDescription
      finalFocus={() =>
        document.querySelector<HTMLButtonElement>("[data-settings-entry]")
      }
    >
      {error && (
        <Alert variant="destructive">
          <AlertDescription>
            {t(`errors.${error.code}`, {
              defaultValue: t("errors.internal"),
            })}
          </AlertDescription>
        </Alert>
      )}
      <FieldGroup className="settings-content">
        <FieldSet className="settings-section">
          <FieldLegend variant="label">
            <span className="flex items-center gap-1.5">
              <Settings2
                className="size-3.5 text-muted-foreground"
                aria-hidden="true"
              />
              {t("general")}
            </span>
          </FieldLegend>
          <FieldGroup className="settings-section-body">
            <Field orientation="horizontal">
              <FieldLabel htmlFor="settings-appearance">
                {t("appearance")}
              </FieldLabel>
              <NativeSelect
                id="settings-appearance"
                value={preferences.theme}
                onChange={(event) =>
                  onChange({
                    theme: event.target.value as Preferences["theme"],
                  })
                }
              >
                {["dark", "light", "system"].map((value) => (
                  <NativeSelectOption key={value} value={value}>
                    {t(value)}
                  </NativeSelectOption>
                ))}
              </NativeSelect>
            </Field>
            <Field orientation="horizontal">
              <FieldLabel htmlFor="settings-language">
                {t("language")}
              </FieldLabel>
              <NativeSelect
                id="settings-language"
                value={preferences.language}
                onChange={(event) =>
                  onChange({
                    language: event.target.value as Preferences["language"],
                  })
                }
              >
                <NativeSelectOption value="zh-CN">中文简体</NativeSelectOption>
                <NativeSelectOption value="en">English</NativeSelectOption>
                <NativeSelectOption value="system">
                  {t("system")}
                </NativeSelectOption>
              </NativeSelect>
            </Field>
          </FieldGroup>
        </FieldSet>
        <Separator />
        <FieldSet className="settings-section">
          <FieldLegend variant="label">
            <span className="flex items-center gap-1.5">
              <FolderPlus
                className="size-3.5 text-muted-foreground"
                aria-hidden="true"
              />
              {t("addPreferences")}
            </span>
          </FieldLegend>
          <FieldGroup className="settings-section-body">
            <FieldSet>
              <FieldLegend
                variant="label"
                className="settings-preference-label"
              >
                {t("folderContentsPreferences")}
              </FieldLegend>
              <FieldGroup>
                {(["includeFiles", "includeFolders", "recursive"] as const).map(
                  (key) => (
                    <Field key={key} orientation="horizontal">
                      <Checkbox
                        id={`settings-${key}`}
                        checked={preferences[key]}
                        onCheckedChange={(checked) =>
                          onChange({ [key]: checked })
                        }
                      />
                      <FieldLabel htmlFor={`settings-${key}`}>
                        {t(key)}
                      </FieldLabel>
                    </Field>
                  ),
                )}
              </FieldGroup>
            </FieldSet>
          </FieldGroup>
        </FieldSet>
        <Separator />
        <FieldSet className="settings-section">
          <FieldLegend variant="label">
            <span className="flex items-center gap-1.5">
              <History
                className="size-3.5 text-muted-foreground"
                aria-hidden="true"
              />
              {t("history")}
            </span>
          </FieldLegend>
          <FieldGroup className="settings-section-body">
            <Field orientation="horizontal">
              <FieldLabel htmlFor="settings-log-retention">
                {t("logRetention")}
              </FieldLabel>
              <NativeSelect
                id="settings-log-retention"
                aria-describedby="log-retention-description"
                value={preferences.logRetention}
                onChange={(event) =>
                  onChange({
                    logRetention: event.target
                      .value as Preferences["logRetention"],
                  })
                }
              >
                {logRetentionOptions.map((value) => (
                  <NativeSelectOption key={value} value={value}>
                    {t(`logRetentionOptions.${value}`)}
                  </NativeSelectOption>
                ))}
              </NativeSelect>
            </Field>
            <FieldDescription id="log-retention-description">
              {t("logRetentionDescription")}
            </FieldDescription>
          </FieldGroup>
        </FieldSet>
        <Separator />
        <FieldSet className="settings-section">
          <FieldLegend variant="label">
            <span className="flex items-center gap-1.5">
              <Film
                className="size-3.5 text-muted-foreground"
                aria-hidden="true"
              />
              {t("mediaSettings")}
            </span>
          </FieldLegend>
          <FieldGroup className="settings-section-body">
            <Field orientation="horizontal">
              <FieldLabel htmlFor="settings-video-time-local">
                {t("videoTimeLocal")}
              </FieldLabel>
              <Switch
                id="settings-video-time-local"
                aria-describedby="video-time-local-description"
                checked={preferences.videoTimeLocal}
                onCheckedChange={(checked) =>
                  onChange({ videoTimeLocal: checked })
                }
              />
            </Field>
            <FieldDescription id="video-time-local-description">
              {t("videoTimeLocalDescription")}
            </FieldDescription>
          </FieldGroup>
        </FieldSet>
      </FieldGroup>
    </AppDialog>
  );
}
