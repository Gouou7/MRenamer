import {
  useEffect,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { useTranslation } from "react-i18next";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { Braces, Calendar } from "lucide-react";
import { Input } from "@/components/ui/input";
import { Button } from "@/components/ui/button";
import {
  Field,
  FieldLabel,
  FieldDescription,
  FieldError,
} from "@/components/ui/field";
import {
  ContextMenu,
  ContextMenuTrigger,
  ContextMenuContent,
  ContextMenuGroup,
  ContextMenuItem,
  ContextMenuLabel,
  ContextMenuSeparator,
  ContextMenuSub,
  ContextMenuSubTrigger,
  ContextMenuSubContent,
} from "@/components/ui/context-menu";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import {
  variableCategories,
  useVariables,
  type VariableDefinition,
} from "@/lib/variables";
import { useTemplateInsert } from "@/lib/template-insert";
import { readClipboardText, writeClipboardText } from "@/lib/clipboard";
import type {
  AppError,
  SamplePreview,
  TemplateToken,
  TemplateValidation,
} from "@/lib/types";

const DATE_FORMAT_PRESETS = [
  { format: "YYYYMMDD", example: "20260105" },
  { format: "YYYY-MM-DD", example: "2026-01-05" },
  { format: "YYYY-MM-DD_HH-mm-ss", example: "2026-01-05_09-05-07" },
  { format: "YYYY-MM-DD HH.mm", example: "2026-01-05 09.05" },
  { format: "YYYY年MM月DD日", example: "2026年01月05日" },
] as const;

type AutocompleteTrigger = {
  start: number;
  query: string;
};

function detectAutocompleteTrigger(
  value: string,
  caret: number,
): AutocompleteTrigger | null {
  for (let i = caret - 1; i >= 0; i--) {
    const ch = value[i];
    if (ch === ">" || ch === ":" || ch === "\n" || ch === "\r") return null;
    if (ch === "<") {
      // Count consecutive '<' ending at i; an even count means escaped literals (e.g. '<<').
      let run = 0;
      for (let j = i; j >= 0 && value[j] === "<"; j--) run++;
      if (run % 2 === 0) return null;
      const query = value.slice(i + 1, caret);
      if (query && !/^[a-zA-Z0-9]+$/.test(query)) return null;
      return { start: i, query };
    }
  }
  return null;
}

function findDateVariableRange(
  value: string,
  caret: number,
  variables: VariableDefinition[],
): { start: number; end: number; name: string } | null {
  const dateNames = new Map(
    variables
      .filter((v) => v.paramKind === "dateFormat")
      .map((v) => [v.name.toLowerCase(), v.name]),
  );
  const regex = /<<|>>|<([a-zA-Z0-9]+)(?::[^<>]*)?>/g;
  let fallback: { start: number; end: number; name: string } | null = null;
  for (let match = regex.exec(value); match; match = regex.exec(value)) {
    if (!match[1]) continue;
    const canonical = dateNames.get(match[1].toLowerCase());
    if (!canonical) continue;
    const range = {
      start: match.index,
      end: match.index + match[0].length,
      name: canonical,
    };
    if (caret >= range.start && caret <= range.end) return range;
    fallback = range;
  }
  return fallback;
}

function tokenizeBrowserFallback(
  input: string,
  variables: VariableDefinition[],
): TemplateToken[] {
  const known = new Set(variables.map((v) => v.name.toLowerCase()));
  const tokens: TemplateToken[] = [];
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
        break;
      }
      const inner = input.slice(i + 1, close);
      const colon = inner.indexOf(":");
      const name = colon === -1 ? inner : inner.slice(0, colon);
      const isValid =
        /^[a-zA-Z0-9]+$/.test(name) && known.has(name.toLowerCase());
      tokens.push({
        start: i,
        end: close + 1,
        kind: isValid ? "variable" : "error",
      });
      i = close + 1;
    } else if (ch === ">") {
      tokens.push({ start: i, end: i + 1, kind: "error" });
      i += 1;
    } else {
      i += 1;
    }
  }
  return tokens;
}

function renderHighlightedText(value: string, tokens: TemplateToken[]) {
  if (!value) return null;
  if (!tokens.length) return value;
  const parts: ReactNode[] = [];
  let cursor = 0;
  for (const token of tokens) {
    if (token.start < cursor || token.end > value.length) continue;
    if (token.start > cursor) parts.push(value.slice(cursor, token.start));
    const slice = value.slice(token.start, token.end);
    parts.push(
      <mark
        key={`${token.start}-${token.end}`}
        className={
          token.kind === "variable"
            ? "template-token-var"
            : token.kind === "escape"
              ? "template-token-escape"
              : "template-token-error"
        }
      >
        {slice}
      </mark>,
    );
    cursor = token.end;
  }
  if (cursor < value.length) parts.push(value.slice(cursor));
  return parts;
}

export function TemplateField({
  label,
  value,
  onChange,
  disabled = false,
  samplePreview = null,
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  disabled?: boolean;
  samplePreview?: SamplePreview | null;
}) {
  const { t } = useTranslation();
  const variables = useVariables();
  const insertBridge = useTemplateInsert();
  const id = useId();
  const listId = `${id}-autocomplete`;
  const input = useRef<HTMLInputElement>(null);
  const highlightRef = useRef<HTMLDivElement>(null);
  const latestOnChange = useRef(onChange);
  const latestValue = useRef(value);
  useLayoutEffect(() => {
    latestOnChange.current = onChange;
    latestValue.current = value;
  }, [onChange, value]);
  const selection = useRef({ start: 0, end: 0, value });
  const interaction = useRef(0);
  const [selected, setSelected] = useState(false);
  const [pending, setPending] = useState(false);
  const [clipboardError, setClipboardError] = useState("");
  const [validation, setValidation] = useState<TemplateValidation | null>(null);
  const [trigger, setTrigger] = useState<AutocompleteTrigger | null>(null);
  const [activeIndex, setActiveIndex] = useState(0);

  const captureSelection = () => {
    ++interaction.current;
    const element = input.current;
    if (!element) return;
    selection.current = {
      start: element.selectionStart ?? 0,
      end: element.selectionEnd ?? 0,
      value: element.value,
    };
    setSelected(selection.current.start !== selection.current.end);
  };

  const restoreSelection = (start: number, end = start) => {
    const element = input.current;
    const current = interaction.current;
    requestAnimationFrame(() => {
      if (
        current !== interaction.current ||
        element !== input.current ||
        !element ||
        element.matches(":disabled")
      )
        return;
      element.focus({ preventScroll: true });
      element.setSelectionRange(start, end);
      selection.current = {
        start,
        end,
        value: element.value,
      };
    });
  };

  const replaceSelection = (text: string, caretOffsetFromEnd = 0) => {
    const { start, end, value: previous } = selection.current;
    const next = previous.slice(0, start) + text + previous.slice(end);
    latestOnChange.current(next);
    setClipboardError("");
    const caret = Math.max(start, start + text.length - caretOffsetFromEnd);
    selection.current = { start: caret, end: caret, value: next };
    restoreSelection(caret);
  };

  const targetRef = useRef({
    insert: (snippet: string, caretOffsetFromEnd = 0) => {
      replaceSelection(snippet, caretOffsetFromEnd);
    },
  });
  useLayoutEffect(() => {
    targetRef.current = {
      insert: (snippet: string, caretOffsetFromEnd = 0) => {
        const element = input.current;
        if (element) {
          const start =
            selection.current.value === latestValue.current
              ? selection.current.start
              : latestValue.current.length;
          const end =
            selection.current.value === latestValue.current
              ? selection.current.end
              : latestValue.current.length;
          selection.current = {
            start,
            end,
            value: latestValue.current,
          };
        }
        replaceSelection(snippet, caretOffsetFromEnd);
      },
    };
  });

  useEffect(() => {
    const target = targetRef.current;
    return () => {
      insertBridge?.clearTarget(target);
    };
  }, [insertBridge]);

  // Debounced Rust template validation in desktop mode.
  useEffect(() => {
    if (!value) {
      setValidation(null);
      return;
    }
    if (!isTauri()) {
      setValidation(null);
      return;
    }
    let cancelled = false;
    const timer = setTimeout(() => {
      void invoke<TemplateValidation>("validate_template", { input: value })
        .then((result) => {
          if (!cancelled) setValidation(result);
        })
        .catch(() => {
          // Leave preview validation to handle unexpected errors.
        });
    }, 150);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [value]);

  const highlightTokens = useMemo(() => {
    if (!value) return [];
    if (isTauri() && validation) return validation.tokens;
    return tokenizeBrowserFallback(value, variables);
  }, [value, validation, variables]);

  const suggestions = useMemo(() => {
    if (!trigger) return [];
    const q = trigger.query.trim().toLowerCase();
    if (!q) return variables;
    return variables.filter(
      (variable) =>
        variable.name.toLowerCase().includes(q) ||
        t(variable.labelKey).toLowerCase().includes(q) ||
        t(variable.descriptionKey).toLowerCase().includes(q),
    );
  }, [trigger, variables, t]);

  const safeActiveIndex =
    suggestions.length > 0 ? activeIndex % suggestions.length : 0;

  const updateTrigger = (nextValue: string, caret: number) => {
    const found = detectAutocompleteTrigger(nextValue, caret);
    setTrigger(found);
    if (found) setActiveIndex(0);
  };

  const applySuggestion = (variable: VariableDefinition) => {
    if (!trigger) return;
    const element = input.current;
    const caret =
      element?.selectionStart ?? trigger.start + 1 + trigger.query.length;
    const withParam = variable.paramKind !== "none";
    const snippet = withParam ? `<${variable.name}:>` : `<${variable.name}>`;
    const next = value.slice(0, trigger.start) + snippet + value.slice(caret);
    const nextCaret = trigger.start + snippet.length - (withParam ? 1 : 0);
    ++interaction.current;
    latestOnChange.current(next);
    selection.current = { start: nextCaret, end: nextCaret, value: next };
    setClipboardError("");
    setTrigger(null);
    restoreSelection(nextCaret);
  };

  const applyDateFormatPreset = (format: string) => {
    captureSelection();
    const caret = selection.current.start;
    const range = findDateVariableRange(value, caret, variables);
    if (range) {
      const replacement = `<${range.name}:${format}>`;
      const next =
        value.slice(0, range.start) + replacement + value.slice(range.end);
      const nextCaret = range.start + replacement.length;
      ++interaction.current;
      latestOnChange.current(next);
      selection.current = { start: nextCaret, end: nextCaret, value: next };
      setClipboardError("");
      setTrigger(null);
      restoreSelection(nextCaret);
    } else {
      replaceSelection(`<Modified:${format}>`);
    }
  };

  const syncScroll = () => {
    if (highlightRef.current && input.current) {
      highlightRef.current.scrollLeft = input.current.scrollLeft;
    }
  };

  const editClipboard = async (action: "copy" | "cut" | "paste") => {
    const saved = { ...selection.current };
    const element = input.current;
    setPending(true);
    setClipboardError("");
    try {
      let text = "";
      if (action === "paste") text = await readClipboardText();
      else await writeClipboardText(saved.value.slice(saved.start, saved.end));
      if (element !== input.current || !element || element.matches(":disabled"))
        return;
      if (element.value !== saved.value) {
        setClipboardError("clipboardChanged");
        return;
      }
      if (action !== "copy") {
        if (
          element.selectionStart !== saved.start ||
          element.selectionEnd !== saved.end
        ) {
          setClipboardError("clipboardChanged");
          return;
        }
        selection.current = saved;
        replaceSelection(text.replace(/[\r\n]/g, ""));
      }
    } catch {
      if (element === input.current) {
        setClipboardError("clipboardFailed");
      }
    } finally {
      setPending(false);
    }
  };

  const validationError: AppError | null =
    value && validation && !validation.valid
      ? (validation.error ?? null)
      : null;
  const errorText = clipboardError
    ? t(clipboardError)
    : validationError
      ? t(`errors.${validationError.detail || validationError.code}`, {
          ...validationError.params,
          defaultValue: t("errors.invalidRule"),
        })
      : "";
  const invalid = Boolean(errorText);
  const showSample =
    Boolean(value) &&
    !validationError &&
    Boolean(samplePreview) &&
    !samplePreview?.error;
  const describedBy = `${id}-help${invalid ? ` ${id}-error` : ""}`;

  return (
    <Field data-invalid={invalid} data-disabled={disabled}>
      <div className="flex items-center justify-between gap-2">
        <FieldLabel htmlFor={id}>{label}</FieldLabel>
        <div className="flex items-center gap-1">
          <DropdownMenu>
            <DropdownMenuTrigger
              render={
                <Button
                  type="button"
                  variant="ghost"
                  size="icon-xs"
                  disabled={disabled || pending}
                  aria-label={t("dateFormatHelper")}
                  title={t("dateFormatHelper")}
                />
              }
            >
              <Calendar />
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="w-auto min-w-52">
              <DropdownMenuGroup>
                <DropdownMenuLabel>{t("dateFormatPresets")}</DropdownMenuLabel>
                {DATE_FORMAT_PRESETS.map((preset) => (
                  <DropdownMenuItem
                    key={preset.format}
                    onClick={() => applyDateFormatPreset(preset.format)}
                  >
                    <code>{preset.format}</code>
                    <span className="ml-auto text-xs text-muted-foreground tabular-nums">
                      {preset.example}
                    </span>
                  </DropdownMenuItem>
                ))}
              </DropdownMenuGroup>
            </DropdownMenuContent>
          </DropdownMenu>
          {insertBridge && (
            <Button
              type="button"
              variant="ghost"
              size="icon-xs"
              disabled={disabled || pending}
              aria-label={t("openVariablesPanel")}
              title={t("openVariablesPanel")}
              onClick={() => {
                if (input.current) {
                  selection.current = {
                    start:
                      document.activeElement === input.current
                        ? (input.current.selectionStart ?? value.length)
                        : selection.current.value === value
                          ? selection.current.start
                          : value.length,
                    end:
                      document.activeElement === input.current
                        ? (input.current.selectionEnd ?? value.length)
                        : selection.current.value === value
                          ? selection.current.end
                          : value.length,
                    value,
                  };
                }
                insertBridge.registerTarget(targetRef.current);
                insertBridge.openVariables();
              }}
            >
              <Braces />
            </Button>
          )}
        </div>
      </div>
      <div className="template-input-wrap">
        <div
          ref={highlightRef}
          className="template-highlight-layer"
          aria-hidden="true"
        >
          {renderHighlightedText(value, highlightTokens)}
        </div>
        <ContextMenu disabled={disabled || pending}>
          <ContextMenuTrigger onContextMenuCapture={captureSelection}>
            <Input
              id={id}
              ref={input}
              className="template-highlight-input"
              value={value}
              disabled={disabled}
              readOnly={pending}
              aria-invalid={invalid}
              aria-describedby={describedBy}
              aria-autocomplete="list"
              aria-expanded={trigger !== null}
              aria-controls={trigger !== null ? listId : undefined}
              onFocus={() => {
                insertBridge?.registerTarget(targetRef.current);
              }}
              onBlur={() => {
                setTrigger(null);
              }}
              onScroll={syncScroll}
              onSelect={(event) => {
                const element = event.currentTarget;
                selection.current = {
                  start: element.selectionStart ?? 0,
                  end: element.selectionEnd ?? 0,
                  value: element.value,
                };
              }}
              onChange={(event) => {
                const nextValue = event.target.value;
                const caret = event.target.selectionStart ?? nextValue.length;
                setClipboardError("");
                onChange(nextValue);
                selection.current = {
                  start: caret,
                  end: caret,
                  value: nextValue,
                };
                updateTrigger(nextValue, caret);
                syncScroll();
              }}
              onKeyDown={(event) => {
                ++interaction.current;
                if (trigger !== null) {
                  if (event.key === "ArrowDown" && suggestions.length) {
                    event.preventDefault();
                    setActiveIndex((i) => (i + 1) % suggestions.length);
                    return;
                  }
                  if (event.key === "ArrowUp" && suggestions.length) {
                    event.preventDefault();
                    setActiveIndex(
                      (i) => (i - 1 + suggestions.length) % suggestions.length,
                    );
                    return;
                  }
                  if (
                    (event.key === "Enter" || event.key === "Tab") &&
                    suggestions.length
                  ) {
                    event.preventDefault();
                    applySuggestion(suggestions[safeActiveIndex]);
                    return;
                  }
                  if (event.key === "Escape") {
                    event.preventDefault();
                    event.stopPropagation();
                    setTrigger(null);
                    return;
                  }
                }
                if (
                  event.key === "ContextMenu" ||
                  (event.shiftKey && event.key === "F10")
                ) {
                  event.preventDefault();
                  const bounds = event.currentTarget.getBoundingClientRect();
                  event.currentTarget.dispatchEvent(
                    new MouseEvent("contextmenu", {
                      bubbles: true,
                      cancelable: true,
                      clientX: bounds.left + 8,
                      clientY: bounds.bottom,
                    }),
                  );
                }
              }}
              onPointerDown={() => {
                ++interaction.current;
                setTrigger(null);
              }}
            />
          </ContextMenuTrigger>
          <ContextMenuContent finalFocus={input}>
            <ContextMenuGroup>
              <ContextMenuItem
                disabled={!selected}
                onClick={() => void editClipboard("cut")}
              >
                {t("textCut")}
              </ContextMenuItem>
              <ContextMenuItem
                disabled={!selected}
                onClick={() => void editClipboard("copy")}
              >
                {t("textCopy")}
              </ContextMenuItem>
              <ContextMenuItem onClick={() => void editClipboard("paste")}>
                {t("textPaste")}
              </ContextMenuItem>
              <ContextMenuItem
                disabled={!value}
                onClick={() => restoreSelection(0, value.length)}
              >
                {t("textSelectAll")}
              </ContextMenuItem>
            </ContextMenuGroup>
            <ContextMenuSeparator />
            <ContextMenuGroup>
              <ContextMenuSub>
                <ContextMenuSubTrigger>
                  {t("insertVariable")}
                </ContextMenuSubTrigger>
                <ContextMenuSubContent className="variable-menu">
                  {variableCategories.map((category) => (
                    <ContextMenuGroup key={category}>
                      <ContextMenuLabel>
                        {t(`variableCategories.${category}`)}
                      </ContextMenuLabel>
                      {variables
                        .filter((variable) => variable.category === category)
                        .map((variable) => (
                          <ContextMenuItem
                            key={variable.name}
                            label={t(variable.labelKey)}
                            onClick={() =>
                              replaceSelection(`<${variable.name}>`)
                            }
                          >
                            <span>{t(variable.labelKey)}</span>
                            <code className="ml-auto">{`<${variable.name}>`}</code>
                          </ContextMenuItem>
                        ))}
                    </ContextMenuGroup>
                  ))}
                </ContextMenuSubContent>
              </ContextMenuSub>
            </ContextMenuGroup>
          </ContextMenuContent>
        </ContextMenu>
        {trigger !== null && (
          <div
            id={listId}
            role="listbox"
            aria-label={t("templateAutocompleteLabel")}
            className="template-autocomplete"
          >
            {suggestions.length ? (
              suggestions.map((variable, index) => (
                <button
                  key={variable.name}
                  type="button"
                  role="option"
                  aria-selected={index === safeActiveIndex}
                  className={
                    index === safeActiveIndex
                      ? "template-autocomplete-item is-active"
                      : "template-autocomplete-item"
                  }
                  onMouseDown={(event) => {
                    event.preventDefault();
                    applySuggestion(variable);
                  }}
                >
                  <span>{t(variable.labelKey)}</span>
                  <code>{`<${variable.name}>`}</code>
                </button>
              ))
            ) : (
              <div className="px-2.5 py-2 text-xs text-muted-foreground">
                {t("templateNoMatches")}
              </div>
            )}
          </div>
        )}
      </div>
      <FieldDescription id={`${id}-help`}>
        {t("templateInputHelp")}
      </FieldDescription>
      {showSample && samplePreview && (
        <p className="template-sample-preview">
          {t("templateSamplePreview", { name: samplePreview.newName })}
        </p>
      )}
      {invalid && <FieldError id={`${id}-error`}>{errorText}</FieldError>}
    </Field>
  );
}
