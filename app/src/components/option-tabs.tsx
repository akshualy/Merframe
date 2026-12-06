import type { ReactNode } from "react";
import {
  Tabs,
  TabsList,
  type TabsListVariant,
  TabsTrigger,
} from "@/components/ui/tabs";

export interface OptionTab<T extends string> {
  value: T;
  label: string;
  icon?: ReactNode;
  mark?: string | false;
}

export function OptionTabsList<T extends string>({
  options,
  variant,
}: {
  options: OptionTab<T>[];
  variant?: TabsListVariant;
}) {
  return (
    <TabsList variant={variant}>
      {options.map((option) => (
        <TabsTrigger key={option.value} value={option.value}>
          {option.icon}
          {option.label}
          {option.mark && (
            <span
              role="img"
              aria-label={option.mark}
              className="bg-warning size-2 rounded-full"
            />
          )}
        </TabsTrigger>
      ))}
    </TabsList>
  );
}

export function OptionTabs<T extends string>({
  value,
  options,
  onChange,
  variant,
}: {
  value: T;
  options: OptionTab<T>[];
  onChange: (value: T) => void;
  variant?: TabsListVariant;
}) {
  return (
    <Tabs
      className="shrink-0"
      value={value}
      onValueChange={(next) => onChange(next as T)}
    >
      <OptionTabsList options={options} variant={variant} />
    </Tabs>
  );
}
