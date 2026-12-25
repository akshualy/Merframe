import { FilterField } from "@/components/filter-grid";
import { OptionSelect } from "@/components/option-select";
import type { FilterOption } from "@/lib/filters";
import { cn } from "@/lib/utils";

export function FilterSingleSelect<T extends string>({
  label,
  value,
  options,
  onChange,
  disabled,
}: {
  label: string;
  value: T;
  options: readonly FilterOption<T>[];
  onChange: (value: T) => void;
  disabled?: boolean;
}) {
  return (
    <FilterField label={label}>
      <OptionSelect
        label={label}
        value={value}
        options={options}
        onChange={onChange}
        size="sm"
        dense
        className="w-full"
        disabled={disabled}
      />
    </FilterField>
  );
}

interface AnySelectProps<T extends string> {
  label: string;
  value: T | null;
  options: readonly FilterOption<T>[];
  onChange: (value: T | null) => void;
  anyLabel?: string;
  disabled?: boolean;
}

export function AnySelect<T extends string>({
  label,
  value,
  options,
  onChange,
  anyLabel = "Any",
  disabled,
}: AnySelectProps<T>) {
  return (
    <OptionSelect
      label={label}
      value={value}
      options={options}
      onChange={onChange}
      anyLabel={anyLabel}
      size="sm"
      dense
      className={cn(
        "w-full min-w-0",
        value === null && "text-muted-foreground",
      )}
      disabled={disabled}
    />
  );
}

export function FilterSelect<T extends string>(props: AnySelectProps<T>) {
  return (
    <FilterField label={props.label}>
      <AnySelect {...props} />
    </FilterField>
  );
}
