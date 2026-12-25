import { FilterField } from "@/components/filter-grid";
import { AnySelect } from "@/components/filter-select";
import { Input } from "@/components/ui/input";
import { plainOptions } from "@/lib/filters";

interface NumberFilter {
  label: string;
  placeholder: string;
  value: number | null;
  onChange: (value: number | null) => void;
}

export function FilterNumberInput({
  label,
  placeholder,
  min = 0,
  value,
  onChange,
}: NumberFilter & { min?: number }) {
  return (
    <Input
      type="number"
      min={min}
      aria-label={label}
      placeholder={placeholder}
      value={value ?? ""}
      onChange={(event) =>
        onChange(event.target.value === "" ? null : Number(event.target.value))
      }
      className="h-8 text-xs md:text-xs"
    />
  );
}

function FilterNumberSelect({
  label,
  placeholder,
  choices,
  value,
  onChange,
}: NumberFilter & { choices: readonly number[] }) {
  return (
    <AnySelect
      label={label}
      value={value === null ? null : String(value)}
      options={plainOptions(choices.map(String))}
      onChange={(next) => onChange(next === null ? null : Number(next))}
      anyLabel={placeholder}
    />
  );
}

export function FilterRange({
  label,
  choices,
  min,
  max,
  onMinChange,
  onMaxChange,
}: {
  label: string;
  choices?: readonly number[];
  min: number | null;
  max: number | null;
  onMinChange: (min: number | null) => void;
  onMaxChange: (max: number | null) => void;
}) {
  const bounds: NumberFilter[] = [
    {
      label: `Minimum ${label}`,
      placeholder: "Min",
      value: min,
      onChange: onMinChange,
    },
    {
      label: `Maximum ${label}`,
      placeholder: "Max",
      value: max,
      onChange: onMaxChange,
    },
  ];

  return (
    <FilterField label={label}>
      <div className="flex gap-2">
        {bounds.map((bound) =>
          choices ? (
            <FilterNumberSelect
              key={bound.label}
              choices={choices}
              {...bound}
            />
          ) : (
            <FilterNumberInput key={bound.label} {...bound} />
          ),
        )}
      </div>
    </FilterField>
  );
}
