import type { ReactNode } from "react";
import { CountBubble } from "@/components/ui/count-bubble";
import {
  Tabs,
  TabsList,
  type TabsListVariant,
  TabsTrigger,
} from "@/components/ui/tabs";

interface OptionTabMark {
  label: string;
  count: number;
}

export interface OptionTab<T extends string> {
  value: T;
  label: string;
  icon?: ReactNode;
  mark?: OptionTabMark;
}

function TabMark({ mark: { label, count } }: { mark: OptionTabMark }) {
  return (
    <CountBubble
      role="img"
      aria-label={`${label}: ${count}`}
      tone="primary"
      className="absolute -top-2 -right-2"
    >
      {count > 9 ? "9+" : count}
    </CountBubble>
  );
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
          {option.icon && (
            <span className="relative flex">
              {option.icon}
              {option.mark && option.mark.count > 0 && (
                <TabMark mark={option.mark} />
              )}
            </span>
          )}
          {option.label}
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
