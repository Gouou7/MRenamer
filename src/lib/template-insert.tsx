import {
  createContext,
  useCallback,
  useContext,
  useRef,
  useState,
  type ReactNode,
} from "react";

type InsertTarget = {
  insert: (snippet: string, caretOffsetFromEnd?: number) => void;
};

type TemplateInsertContextValue = {
  registerTarget: (target: InsertTarget | null) => void;
  clearTarget: (target: InsertTarget) => void;
  hasTarget: boolean;
  insertSnippet: (snippet: string, caretOffsetFromEnd?: number) => boolean;
  openVariables: () => void;
};

const TemplateInsertContext = createContext<TemplateInsertContextValue | null>(
  null,
);

export function TemplateInsertProvider({
  openVariables,
  children,
}: {
  openVariables: () => void;
  children: ReactNode;
}) {
  const activeRef = useRef<InsertTarget | null>(null);
  const [hasTarget, setHasTarget] = useState(false);

  const registerTarget = useCallback((target: InsertTarget | null) => {
    activeRef.current = target;
    setHasTarget(target !== null);
  }, []);

  const clearTarget = useCallback((target: InsertTarget) => {
    if (activeRef.current === target) {
      activeRef.current = null;
      setHasTarget(false);
    }
  }, []);

  const insertSnippet = useCallback(
    (snippet: string, caretOffsetFromEnd = 0) => {
      if (!activeRef.current) return false;
      activeRef.current.insert(snippet, caretOffsetFromEnd);
      return true;
    },
    [],
  );

  return (
    <TemplateInsertContext.Provider
      value={{
        registerTarget,
        clearTarget,
        hasTarget,
        insertSnippet,
        openVariables,
      }}
    >
      {children}
    </TemplateInsertContext.Provider>
  );
}

export function useTemplateInsert() {
  return useContext(TemplateInsertContext);
}
