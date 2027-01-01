import {
  createContext,
  useContext,
  useEffect,
  useState,
  type ReactNode,
} from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import catalog from "./variables.json";

export type VariableParamKind = "none" | "dateFormat" | "depth" | "width";

export type VariableDefinition = {
  name: string;
  category: string;
  labelKey: string;
  descriptionKey: string;
  example: string;
  paramKind: VariableParamKind;
  defaultParam?: string;
};

export const variableCategories = [
  "date",
  "name",
  "parent",
  "fileTime",
  "media",
  "audio",
] as const;

const defaultCatalog = catalog as VariableDefinition[];
const VariablesContext = createContext<VariableDefinition[]>(defaultCatalog);

export function VariableCatalogProvider({
  children,
  onError,
}: {
  children: ReactNode;
  onError: (error: unknown) => void;
}) {
  const [variables, setVariables] =
    useState<VariableDefinition[]>(defaultCatalog);
  useEffect(() => {
    if (!isTauri()) return;
    let cancelled = false;
    void invoke<VariableDefinition[]>("list_variables")
      .then((variables) => {
        if (!cancelled) setVariables(variables);
      })
      .catch((error) => {
        if (!cancelled) onError(error);
      });
    return () => {
      cancelled = true;
    };
  }, [onError]);
  return (
    <VariablesContext.Provider value={variables}>
      {children}
    </VariablesContext.Provider>
  );
}

export function useVariables() {
  return useContext(VariablesContext);
}
