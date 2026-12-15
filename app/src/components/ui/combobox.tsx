import { CheckIcon, ChevronDownIcon } from "lucide-react";
import { useRef, useState } from "react";
import { SearchInput } from "@/components/search-input";
import {
  Command,
  CommandInput,
  CommandItem,
  CommandList,
} from "@/components/ui/command";
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@/components/ui/popover";
import { selectTriggerClass } from "@/components/ui/select";
import { type FilterOption, matchesText } from "@/lib/filters";
import { cn } from "@/lib/utils";

function ComboboxOptions({
  value,
  options,
  dense,
  onSearch,
  onPick,
}: {
  value: string;
  options: readonly FilterOption[];
  dense?: boolean;
  onSearch: () => void;
  onPick: (value: string) => void;
}) {
  const [query, setQuery] = useState("");
  const matches = options.filter((option) => matchesText(option.label, query));

  return (
    <Command
      shouldFilter={false}
      vimBindings={false}
      label="Search"
      defaultValue={value}
    >
      <div className="border-b p-1">
        <CommandInput value={query}>
          <SearchInput
            value={query}
            onValueChange={(next) => {
              setQuery(next);
              onSearch();
            }}
            onKeyDown={(e) => {
              if (e.key === "Home" || e.key === "End") {
                e.stopPropagation();
              }
            }}
            placeholder="Search"
            className="w-full min-w-40"
          />
        </CommandInput>
      </div>
      <CommandList className="p-1">
        {matches.map((option) => (
          <CommandItem
            key={option.value}
            value={option.value}
            onSelect={() => onPick(option.value)}
            className={cn(
              "data-[selected=true]:bg-accent data-[selected=true]:text-accent-foreground relative rounded-sm pr-8 pl-2 text-base",
              dense && "text-xs",
            )}
          >
            {option.label}
            {option.value === value && (
              <CheckIcon className="text-muted-foreground absolute right-2 size-4" />
            )}
          </CommandItem>
        ))}
        {matches.length === 0 && (
          <p className="text-muted-foreground px-2 py-1.5 text-sm">
            Nothing matches.
          </p>
        )}
      </CommandList>
    </Command>
  );
}

function Combobox({
  id,
  label,
  value,
  options,
  onChange,
  size = "default",
  dense,
  className,
  disabled,
}: {
  id?: string;
  label?: string;
  value: string;
  options: readonly FilterOption[];
  onChange: (value: string) => void;
  size?: "sm" | "default";
  dense?: boolean;
  className?: string;
  disabled?: boolean;
}) {
  const [open, setOpen] = useState(false);
  const [heldSide, setHeldSide] = useState<"top" | "bottom">();
  const content = useRef<HTMLDivElement>(null);

  const show = (next: boolean) => {
    setOpen(next);
    setHeldSide(undefined);
  };

  return (
    <Popover open={open} onOpenChange={show}>
      <PopoverTrigger asChild>
        <button
          type="button"
          id={id}
          role="combobox"
          aria-label={label}
          aria-expanded={open}
          data-size={size}
          disabled={disabled}
          onKeyDown={(e) => {
            if (e.key === "ArrowDown" || e.key === "ArrowUp") {
              e.preventDefault();
              show(true);
            }
          }}
          className={cn(selectTriggerClass, dense && "text-xs", className)}
        >
          <span data-slot="select-value">
            {options.find((option) => option.value === value)?.label}
          </span>
          <ChevronDownIcon className="size-4 opacity-50" />
        </button>
      </PopoverTrigger>
      <PopoverContent
        ref={content}
        align="start"
        side={heldSide}
        avoidCollisions={heldSide === undefined}
        className="w-auto min-w-(--radix-popover-trigger-width) p-0"
      >
        <ComboboxOptions
          value={value}
          options={options}
          dense={dense}
          onSearch={() =>
            setHeldSide(
              content.current?.dataset.side === "top" ? "top" : "bottom",
            )
          }
          onPick={(picked) => {
            onChange(picked);
            show(false);
          }}
        />
      </PopoverContent>
    </Popover>
  );
}

export { Combobox };
