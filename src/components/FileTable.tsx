import {
  useCallback,
  useMemo,
  useRef,
  useState,
  type ReactNode,
  type RefObject,
} from "react";
import {
  DndContext,
  DragOverlay,
  PointerSensor,
  KeyboardSensor,
  useSensor,
  useSensors,
  useDraggable,
  useDroppable,
  rectIntersection,
  type KeyboardCoordinateGetter,
  type Modifier,
} from "@dnd-kit/core";
import {
  flexRender,
  useReactTable,
  getCoreRowModel,
  type ColumnDef,
  type SortingState,
  type OnChangeFn,
  type Row,
} from "@tanstack/react-table";
import { useVirtualizer } from "@tanstack/react-virtual";
import { useTranslation } from "react-i18next";
import {
  File,
  Folder,
  Link,
  ArrowDownUp,
  Check,
  TriangleAlert,
  Minus,
} from "lucide-react";
import {
  Table,
  TableHeader,
  TableHead,
  TableRow,
  TableBody,
  TableCell,
} from "@/components/ui/table";
import { Checkbox } from "@/components/ui/checkbox";
import { Badge } from "@/components/ui/badge";
import type { PreviewRow } from "@/lib/types";

const rowHeight = 26;
const dropAreaId = "preview-files";

const followPointer: Modifier = ({
  activatorEvent,
  transform,
  overlayNodeRect,
  windowRect,
}) => {
  if (!(activatorEvent instanceof PointerEvent)) return transform;
  const x = activatorEvent.clientX + transform.x + 12;
  const width =
    overlayNodeRect?.width ?? Math.min(360, (windowRect?.width ?? 392) - 32);
  return {
    ...transform,
    x: Math.max(8, Math.min(x, windowRect ? windowRect.width - width - 8 : x)),
    y: activatorEvent.clientY + transform.y + 12,
  };
};

function FileDropBody({
  body,
  height,
  disabled,
  children,
}: {
  body: RefObject<HTMLTableSectionElement | null>;
  height: number;
  disabled: boolean;
  children: ReactNode;
}) {
  // The drop target stays inside the viewport so dnd-kit finds its scrolling ancestor.
  const { setNodeRef } = useDroppable({ id: dropAreaId, disabled });
  const setRef = useCallback(
    (node: HTMLTableSectionElement | null) => {
      body.current = node;
      setNodeRef(node);
    },
    [body, setNodeRef],
  );
  return (
    <TableBody ref={setRef} style={{ height }}>
      {children}
    </TableBody>
  );
}

function DraggableFileRow({
  row,
  start,
  selected,
  disabled,
}: {
  row: Row<PreviewRow>;
  start: number;
  selected: boolean;
  disabled: boolean;
}) {
  const { t } = useTranslation();
  const { setNodeRef, setActivatorNodeRef, attributes, listeners, isDragging } =
    useDraggable({
      id: row.original.id,
      disabled,
      data: { name: row.original.originalName },
    });
  const setRef = useCallback(
    (node: HTMLTableRowElement | null) => {
      setNodeRef(node);
      setActivatorNodeRef(node);
    },
    [setNodeRef, setActivatorNodeRef],
  );
  return (
    <TableRow
      ref={setRef}
      className="file-draggable-row"
      tabIndex={disabled ? -1 : 0}
      aria-disabled={disabled}
      aria-selected={selected}
      aria-label={t("dragFile", { name: row.original.originalName })}
      aria-roledescription={t("fileDraggableRow")}
      aria-describedby={attributes["aria-describedby"]}
      onPointerDown={(event) => {
        if (
          disabled ||
          (event.target as Element).closest(
            "button, input, a, select, textarea, [role=checkbox], [contenteditable=true]",
          )
        )
          return;
        if (event.button === 0)
          event.currentTarget.focus({ preventScroll: true });
        listeners?.onPointerDown?.(event);
      }}
      onKeyDown={(event) => {
        if (event.target === event.currentTarget) listeners?.onKeyDown?.(event);
      }}
      data-row-id={row.original.id}
      data-selected={selected}
      data-error={row.original.error ? "true" : undefined}
      data-dragging={isDragging || undefined}
      style={{ height: rowHeight, transform: `translateY(${start}px)` }}
    >
      {row.getVisibleCells().map((cell) => (
        <TableCell
          key={cell.id}
          style={{ width: cell.column.getSize() }}
          title={
            typeof cell.getValue() === "string"
              ? cell.getValue<string>()
              : undefined
          }
        >
          {flexRender(cell.column.columnDef.cell, cell.getContext())}
        </TableCell>
      ))}
    </TableRow>
  );
}

export function FileTable({
  rows,
  selected,
  onSelected,
  disabled,
  sorting,
  onSorting,
  onReorder,
}: {
  rows: PreviewRow[];
  selected: Set<string>;
  onSelected: (s: Set<string>) => void;
  disabled: boolean;
  sorting: SortingState;
  onSorting: OnChangeFn<SortingState>;
  onReorder: (activeId: string, targetId: string) => void;
}) {
  const { t } = useTranslation();
  const scroll = useRef<HTMLDivElement>(null);
  const body = useRef<HTMLTableSectionElement>(null);
  const [active, setActive] = useState<PreviewRow | null>(null);
  const [insertionIndex, setInsertionIndex] = useState<number | null>(null);
  const target = useRef<number | null>(null);
  const dragY = useRef<number | null>(null);
  const dragName = useRef("");
  const keyboardDrag = useRef(false);
  const sourceIndex = useRef(0);
  const pointerInside = useRef(false);
  const updateTarget = useCallback(() => {
    if (
      keyboardDrag.current ||
      dragY.current === null ||
      !body.current ||
      !rows.length
    )
      return;
    if (!pointerInside.current) {
      target.current = null;
      setInsertionIndex(null);
      return;
    }
    const gap = Math.max(
      0,
      Math.min(
        rows.length,
        Math.round(
          (dragY.current - body.current.getBoundingClientRect().top) /
            rowHeight,
        ),
      ),
    );
    target.current = gap > sourceIndex.current ? gap - 1 : gap;
    setInsertionIndex(target.current === sourceIndex.current ? null : gap);
  }, [rows.length]);
  const keyboardCoordinates: KeyboardCoordinateGetter = (
    event,
    { currentCoordinates },
  ) => {
    const index = target.current;
    if (index === null || !["ArrowUp", "ArrowDown"].includes(event.code))
      return;
    const step = event.code === "ArrowUp" ? -1 : 1;
    if (index + step < 0 || index + step >= rows.length)
      return currentCoordinates;
    target.current = index + step;
    const gap =
      target.current > sourceIndex.current
        ? target.current + 1
        : target.current;
    setInsertionIndex(target.current === sourceIndex.current ? null : gap);
    return {
      x: currentCoordinates.x,
      y: currentCoordinates.y + step * rowHeight,
    };
  };
  const sensors = useSensors(
    useSensor(PointerSensor, { activationConstraint: { distance: 6 } }),
    useSensor(KeyboardSensor, {
      coordinateGetter: keyboardCoordinates,
      scrollBehavior: "auto",
    }),
  );
  const columns = useMemo<ColumnDef<PreviewRow>[]>(
    () => [
      {
        id: "selected",
        size: 46,
        enableSorting: false,
        header: () => (
          <Checkbox
            aria-label={t("selectAll")}
            disabled={disabled}
            checked={
              rows.length > 0 &&
              rows
                .filter((r) => r.kind !== "link" && r.kind !== "unsupported")
                .every((r) => selected.has(r.id))
            }
            onCheckedChange={(value) => {
              const set = new Set(selected);
              rows
                .filter((r) => r.kind !== "link" && r.kind !== "unsupported")
                .forEach((r) => (value ? set.add(r.id) : set.delete(r.id)));
              onSelected(set);
            }}
          />
        ),
        cell: ({ row }) => (
          <Checkbox
            aria-label={t("selectRow")}
            disabled={
              disabled ||
              row.original.kind === "link" ||
              row.original.kind === "unsupported"
            }
            checked={selected.has(row.original.id)}
            onCheckedChange={(value) => {
              const set = new Set(selected);
              value ? set.add(row.original.id) : set.delete(row.original.id);
              onSelected(set);
            }}
          />
        ),
      },
      {
        accessorKey: "kind",
        header: t("kind"),
        size: 84,
        cell: ({ getValue }) => {
          const value = getValue<string>();
          const Icon =
            value === "directory" ? Folder : value === "file" ? File : Link;
          return (
            <span className="type-cell">
              <Icon />
              {t(value)}
            </span>
          );
        },
      },
      { accessorKey: "originalName", header: t("originalName"), size: 250 },
      {
        accessorKey: "newName",
        header: t("newName"),
        size: 270,
        enableSorting: false,
        cell: ({ row }) => (
          <span
            className={
              row.original.error
                ? "conflict-name"
                : row.original.status === "changed"
                  ? "changed-name"
                  : undefined
            }
          >
            {row.original.newName}
          </span>
        ),
      },
      {
        accessorKey: "status",
        header: t("status"),
        size: 190,
        enableSorting: false,
        cell: ({ row }) => {
          const r = row.original;
          const Icon = r.error
            ? TriangleAlert
            : r.status === "changed"
              ? Check
              : Minus;
          return (
            <Badge
              variant={
                r.error
                  ? "destructive"
                  : r.status === "changed"
                    ? "success"
                    : "muted"
              }
              title={
                r.error
                  ? t(`errors.${r.error}`, {
                      ...r.errorParams,
                      reason: r.errorParams?.reason
                        ? t(`variableReasons.${r.errorParams.reason}`)
                        : "",
                    })
                  : r.notice
                    ? t(`notices.${r.notice}`)
                    : undefined
              }
            >
              <Icon data-icon="inline-start" />
              {r.error
                ? t(`errors.${r.error}`, {
                    ...r.errorParams,
                    reason: r.errorParams?.reason
                      ? t(`variableReasons.${r.errorParams.reason}`)
                      : "",
                  })
                : r.notice
                  ? `${t(r.status)} · ${t(`notices.${r.notice}`)}`
                  : t(r.status)}
            </Badge>
          );
        },
      },
      { accessorKey: "originalPath", header: t("originalPath"), size: 330 },
      {
        accessorKey: "targetPath",
        header: t("targetPath"),
        size: 330,
        enableSorting: false,
      },
    ],
    [t, selected, onSelected, rows, disabled],
  );
  const table = useReactTable({
    data: rows,
    columns,
    getCoreRowModel: getCoreRowModel(),
    getRowId: (row) => row.id,
    manualSorting: true,
    state: { sorting },
    onSortingChange: onSorting,
    columnResizeMode: "onChange",
    defaultColumn: { minSize: 40 },
    enableSortingRemoval: false,
  });
  const virtual = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scroll.current,
    estimateSize: () => rowHeight,
    getItemKey: (index) => rows[index].id,
    overscan: 12,
  });
  return (
    <DndContext
      sensors={sensors}
      collisionDetection={(args) => {
        if (!args.pointerCoordinates) return rectIntersection(args);
        const viewport = scroll.current?.getBoundingClientRect();
        const headerBottom = scroll.current
          ?.querySelector("thead")
          ?.getBoundingClientRect().bottom;
        const point = args.pointerCoordinates;
        dragY.current = point.y;
        if (
          !viewport ||
          point.x < viewport.left ||
          point.x > viewport.right ||
          point.y < Math.max(headerBottom ?? viewport.top, viewport.top) ||
          point.y > viewport.bottom
        ) {
          pointerInside.current = false;
          return [];
        }
        pointerInside.current = true;
        return [{ id: dropAreaId }];
      }}
      accessibility={{
        screenReaderInstructions: { draggable: t("fileDragInstructions") },
        announcements: {
          onDragOver: ({ active }) =>
            t("fileDragMove", {
              name: active.data.current?.name ?? dragName.current,
              position: (target.current ?? 0) + 1,
            }),
          onDragStart: ({ active }) =>
            t("fileDragStart", {
              name: active.data.current?.name ?? dragName.current,
              position: rows.findIndex((row) => row.id === active.id) + 1,
            }),
          onDragMove: ({ active }) =>
            t("fileDragMove", {
              name: active.data.current?.name ?? dragName.current,
              position: (target.current ?? 0) + 1,
            }),
          onDragEnd: ({ active }) =>
            t(target.current !== null ? "fileDragEnd" : "fileDragCancel", {
              name: active.data.current?.name ?? dragName.current,
              position: (target.current ?? 0) + 1,
            }),
          onDragCancel: ({ active }) =>
            t("fileDragCancel", {
              name: active.data.current?.name ?? dragName.current,
            }),
        },
      }}
      onDragStart={({ active: drag, activatorEvent }) => {
        const row = rows.find((row) => row.id === drag.id);
        if (!row) return;
        setActive(row);
        dragName.current = row.originalName;
        keyboardDrag.current = activatorEvent instanceof KeyboardEvent;
        const index = rows.indexOf(row);
        sourceIndex.current = index;
        target.current = index;
        setInsertionIndex(null);
      }}
      onDragMove={updateTarget}
      onDragCancel={() => {
        setActive(null);
        setInsertionIndex(null);
        target.current = null;
        dragY.current = null;
        keyboardDrag.current = false;
      }}
      onDragEnd={({ active: drag, over }) => {
        if (!keyboardDrag.current) updateTarget();
        const index = target.current;
        // Keyboard positions remain valid when virtual rows scroll out of the DOM.
        const accepted =
          !disabled &&
          (keyboardDrag.current || over?.id === dropAreaId) &&
          index !== null &&
          !!rows[index];
        setActive(null);
        setInsertionIndex(null);
        dragY.current = null;
        keyboardDrag.current = false;
        if (!accepted || index === null) {
          target.current = null;
          return;
        }
        onReorder(String(drag.id), rows[index].id);
        requestAnimationFrame(() => {
          virtual.scrollToIndex(index, { align: "auto" });
          requestAnimationFrame(() => {
            scroll.current
              ?.querySelector<HTMLTableRowElement>(
                `[data-row-id="${CSS.escape(String(drag.id))}"]`,
              )
              ?.focus({ preventScroll: true });
          });
        });
      }}
    >
      <div
        className="file-scroll"
        ref={scroll}
        onScroll={updateTarget}
        data-testid="file-scroll"
      >
        <Table className="file-table" style={{ width: table.getTotalSize() }}>
          <TableHeader>
            {table.getHeaderGroups().map((group) => (
              <TableRow key={group.id}>
                {group.headers.map((h) => (
                  <TableHead
                    key={h.id}
                    style={{ width: h.getSize() }}
                    aria-sort={
                      h.column.getIsSorted() === "asc"
                        ? "ascending"
                        : h.column.getIsSorted() === "desc"
                          ? "descending"
                          : undefined
                    }
                  >
                    <div className="flex w-full items-center gap-2">
                      {h.column.getCanSort() ? (
                        <button
                          className="column-sort"
                          disabled={disabled || active !== null}
                          onClick={h.column.getToggleSortingHandler()}
                        >
                          {flexRender(
                            h.column.columnDef.header,
                            h.getContext(),
                          )}
                          <ArrowDownUp />
                        </button>
                      ) : (
                        flexRender(h.column.columnDef.header, h.getContext())
                      )}
                    </div>
                    {h.column.getCanResize() && (
                      <div
                        role="separator"
                        aria-label={String(h.column.columnDef.header)}
                        aria-orientation="vertical"
                        className="column-resizer"
                        onMouseDown={h.getResizeHandler()}
                        onTouchStart={h.getResizeHandler()}
                      />
                    )}
                  </TableHead>
                ))}
              </TableRow>
            ))}
          </TableHeader>
          <FileDropBody
            body={body}
            height={virtual.getTotalSize()}
            disabled={disabled}
          >
            {virtual.getVirtualItems().map((item) => {
              const row = table.getRowModel().rows[item.index];
              return (
                <DraggableFileRow
                  key={row.id}
                  row={row}
                  start={item.start}
                  selected={selected.has(row.original.id)}
                  disabled={disabled}
                />
              );
            })}
            {active && insertionIndex !== null && (
              <TableRow
                className="file-insertion-marker"
                aria-hidden="true"
                data-insertion-index={insertionIndex}
                style={{
                  transform: `translateY(${insertionIndex * rowHeight}px)`,
                }}
              >
                <TableCell colSpan={columns.length} />
              </TableRow>
            )}
          </FileDropBody>
        </Table>
      </div>
      <DragOverlay
        dropAnimation={null}
        modifiers={[followPointer]}
        // Pointer coordinates use the viewport origin, independent of virtual row transforms.
        style={
          keyboardDrag.current
            ? undefined
            : { top: 0, left: 0, width: "max-content", height: "auto" }
        }
      >
        {active && (
          <div className="file-drag-overlay">
            <span>{active.originalName}</span>
          </div>
        )}
      </DragOverlay>
    </DndContext>
  );
}
