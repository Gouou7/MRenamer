import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { Plus, Search, X } from "lucide-react";
import { Input } from "@/components/ui/input";
import { Button } from "@/components/ui/button";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import {
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyTitle,
} from "@/components/ui/empty";
import { variableCategories, useVariables } from "@/lib/variables";
import { useTemplateInsert } from "@/lib/template-insert";

const GUIDE_TOKEN_PATTERN =
  /(<[^>]+>|<<|>>|YYYY\/YY\/MM\/M\/DD\/D\/HH\/H\/mm\/m\/ss\/s|(?<=\s)_(?=[，,\s]))/g;

function renderGuideText(text: string) {
  return text.split(GUIDE_TOKEN_PATTERN).map((part, index) => {
    if (!part) return null;
    if (index % 2 === 1) {
      return <code key={index}>{part}</code>;
    }
    return part;
  });
}

export function VariablesReference({
  onInserted,
}: {
  onInserted?: () => void;
}) {
  const { t } = useTranslation();
  const variables = useVariables();
  const insertBridge = useTemplateInsert();
  const [query, setQuery] = useState("");
  const [categoryFilter, setCategoryFilter] = useState<string>("all");

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return variables.filter((variable) => {
      if (categoryFilter !== "all" && variable.category !== categoryFilter) {
        return false;
      }
      if (!q) return true;
      return (
        variable.name.toLowerCase().includes(q) ||
        t(variable.labelKey).toLowerCase().includes(q) ||
        t(variable.descriptionKey).toLowerCase().includes(q)
      );
    });
  }, [variables, query, categoryFilter, t]);

  const visibleCategories = useMemo(
    () =>
      variableCategories.filter((category) =>
        filtered.some((variable) => variable.category === category),
      ),
    [filtered],
  );

  const guideItems = [
    {
      label: t("variablesGuide.syntaxLabel"),
      text: t("variablesGuide.syntax"),
    },
    {
      label: t("variablesGuide.dateLabel"),
      text: t("variablesGuide.date"),
    },
    {
      label: t("variablesGuide.notesLabel"),
      text: t("variablesGuide.notes"),
    },
  ];

  return (
    <section
      className="variables-reference"
      aria-label={t("availableVariables")}
    >
      <ul className="variables-guide">
        {guideItems.map((item) => (
          <li key={item.label}>
            <span className="variables-guide-tag">{item.label}</span>
            <span>{renderGuideText(item.text)}</span>
          </li>
        ))}
      </ul>
      <div className="variables-toolbar">
        <div className="relative flex items-center">
          <Search
            className="pointer-events-none absolute left-2.5 size-3.5 text-muted-foreground"
            aria-hidden="true"
          />
          <Input
            type="search"
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            placeholder={t("searchVariablesPlaceholder")}
            aria-label={t("searchVariablesPlaceholder")}
            className="pl-8 pr-8"
          />
          {query && (
            <Button
              type="button"
              variant="ghost"
              size="icon-xs"
              className="absolute right-1.5"
              aria-label={t("clearSearch")}
              onClick={() => setQuery("")}
            >
              <X />
            </Button>
          )}
        </div>
        <ToggleGroup
          value={[categoryFilter]}
          onValueChange={(values) => {
            const next = values[0];
            setCategoryFilter(next ? String(next) : "all");
          }}
          variant="outline"
          size="sm"
          className="flex-wrap"
        >
          <ToggleGroupItem value="all">
            {t("allVariableCategories")}
          </ToggleGroupItem>
          {variableCategories.map((category) => (
            <ToggleGroupItem key={category} value={category}>
              {t(`variableCategories.${category}`)}
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
      </div>
      {visibleCategories.length ? (
        visibleCategories.map((category) => (
          <section key={category} aria-labelledby={`variables-${category}`}>
            <h3 id={`variables-${category}`}>
              {t(`variableCategories.${category}`)}
            </h3>
            <dl className="variable-definitions">
              {filtered
                .filter((variable) => variable.category === category)
                .map((variable) => (
                  <div key={variable.name}>
                    <div className="flex items-start justify-between gap-2">
                      <div className="min-w-0 flex-1">
                        <dt>
                          <code>{`<${variable.name}>`}</code>{" "}
                          {t(variable.labelKey)}
                        </dt>
                        <dd>
                          {t(variable.descriptionKey)}{" "}
                          <span>
                            {t("variableExample", {
                              example: variable.example,
                            })}
                          </span>
                        </dd>
                      </div>
                      {insertBridge?.hasTarget && (
                        <Button
                          type="button"
                          variant="outline"
                          size="compact"
                          className="shrink-0"
                          onClick={() => {
                            if (
                              insertBridge.insertSnippet(`<${variable.name}>`)
                            ) {
                              onInserted?.();
                            }
                          }}
                        >
                          <Plus data-icon="inline-start" />
                          {t("insertVariableAction")}
                        </Button>
                      )}
                    </div>
                  </div>
                ))}
            </dl>
          </section>
        ))
      ) : (
        <Empty>
          <EmptyHeader>
            <EmptyTitle>{t("templateNoMatches")}</EmptyTitle>
            <EmptyDescription>{t("templateInputHelp")}</EmptyDescription>
          </EmptyHeader>
        </Empty>
      )}
    </section>
  );
}
