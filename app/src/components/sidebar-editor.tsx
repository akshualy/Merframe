import {
  closestCenter,
  DndContext,
  type DragEndEvent,
  KeyboardSensor,
  type Modifier,
  PointerSensor,
  useSensor,
  useSensors,
} from "@dnd-kit/core";
import {
  arrayMove,
  SortableContext,
  sortableKeyboardCoordinates,
  useSortable,
  verticalListSortingStrategy,
} from "@dnd-kit/sortable";
import { CSS } from "@dnd-kit/utilities";
import { Eye, EyeOff, GripVertical, Plus, X } from "lucide-react";
import { type ComponentProps, type ReactNode, useState } from "react";
import { SIDEBAR_PAGES, SidebarLinkIcon } from "@/components/sidebar-pages";
import { Button } from "@/components/ui/button";
import { api } from "@/lib/bridge";
import { cn } from "@/lib/utils";
import { useAppStore } from "@/stores/app-store";
import type { SidebarEntry } from "@/types";

interface SidebarDraftEntry {
  id: string;
  entry: SidebarEntry;
}

function drafted(entry: SidebarEntry): SidebarDraftEntry {
  return {
    id: entry.kind === "page" ? entry.page : crypto.randomUUID(),
    entry,
  };
}

function SidebarRowButton({
  className,
  ...props
}: ComponentProps<typeof Button>) {
  return (
    <Button
      variant="ghost"
      size="icon"
      className={cn("size-7", className)}
      {...props}
    />
  );
}

const verticalOnly: Modifier = ({ transform }) => ({ ...transform, x: 0 });

function SortableRow({
  id,
  name,
  className,
  children,
}: {
  id: string;
  name: string;
  className?: string;
  children: ReactNode;
}) {
  const {
    attributes,
    listeners,
    setNodeRef,
    setActivatorNodeRef,
    transform,
    transition,
    isDragging,
  } = useSortable({ id });

  return (
    <div
      ref={setNodeRef}
      style={{ transform: CSS.Translate.toString(transform), transition }}
      className={cn(
        "flex h-9 shrink-0 items-center gap-1 rounded-lg text-sm font-bold",
        isDragging && "bg-secondary relative z-10",
        className,
      )}
    >
      <SidebarRowButton
        ref={setActivatorNodeRef}
        className="cursor-grab touch-none"
        aria-label={`Move ${name}`}
        {...attributes}
        {...listeners}
      >
        <GripVertical />
      </SidebarRowButton>
      {children}
    </div>
  );
}

export function SidebarEditor({
  entries,
  onClose,
}: {
  entries: SidebarEntry[];
  onClose: () => void;
}) {
  const saveSettings = useAppStore((state) => state.saveSettings);
  const [draft, setDraft] = useState(() => entries.map(drafted));
  const sensors = useSensors(
    useSensor(PointerSensor),
    useSensor(KeyboardSensor, {
      coordinateGetter: sortableKeyboardCoordinates,
    }),
  );

  function move({ active, over }: DragEndEvent) {
    if (over === null || active.id === over.id) {
      return;
    }

    setDraft((rows) =>
      arrayMove(
        rows,
        rows.findIndex((row) => row.id === active.id),
        rows.findIndex((row) => row.id === over.id),
      ),
    );
  }

  function toggleHidden(id: string) {
    setDraft((rows) =>
      rows.map((row) =>
        row.id === id && row.entry.kind === "page"
          ? { id, entry: { ...row.entry, hidden: !row.entry.hidden } }
          : row,
      ),
    );
  }

  async function reset() {
    const defaults = await api.sidebarDefault();
    setDraft(defaults.map(drafted));
  }

  async function save() {
    const error = await saveSettings({
      sidebar: draft.map((row) => row.entry),
    });
    if (error === null) {
      onClose();
    }
  }

  return (
    <>
      <nav className="flex flex-1 flex-col gap-1 overflow-x-hidden overflow-y-auto p-3">
        <DndContext
          sensors={sensors}
          collisionDetection={closestCenter}
          modifiers={[verticalOnly]}
          onDragEnd={move}
        >
          <SortableContext
            items={draft.map((row) => row.id)}
            strategy={verticalListSortingStrategy}
          >
            {draft.map(({ id, entry }) => {
              if (entry.kind === "separator") {
                return (
                  <SortableRow key={id} id={id} name="separator">
                    <div className="flex-1 border-t" />
                    <SidebarRowButton
                      aria-label="Remove separator"
                      onClick={() =>
                        setDraft((rows) => rows.filter((row) => row.id !== id))
                      }
                    >
                      <X />
                    </SidebarRowButton>
                  </SortableRow>
                );
              }

              const { label, icon } = SIDEBAR_PAGES[entry.page];
              return (
                <SortableRow
                  key={id}
                  id={id}
                  name={label}
                  className={cn(entry.hidden && "text-muted-foreground")}
                >
                  <SidebarLinkIcon icon={icon} />
                  <span className="ml-2 flex-1 truncate">{label}</span>
                  <SidebarRowButton
                    aria-label={
                      entry.hidden ? `Show ${label}` : `Hide ${label}`
                    }
                    onClick={() => toggleHidden(id)}
                  >
                    {entry.hidden ? <EyeOff /> : <Eye />}
                  </SidebarRowButton>
                </SortableRow>
              );
            })}
          </SortableContext>
        </DndContext>
      </nav>
      <div className="flex flex-col gap-2 border-t p-3">
        <Button
          variant="outline"
          size="sm"
          onClick={() =>
            setDraft((rows) => [...rows, drafted({ kind: "separator" })])
          }
        >
          <Plus />
          Add Separator
        </Button>
        <Button variant="outline" size="sm" onClick={reset}>
          Reset to Default
        </Button>
        <div className="flex gap-2">
          <Button
            variant="ghost"
            size="sm"
            className="flex-1"
            onClick={onClose}
          >
            Cancel
          </Button>
          <Button size="sm" className="flex-1" onClick={save}>
            Done
          </Button>
        </div>
      </div>
    </>
  );
}
