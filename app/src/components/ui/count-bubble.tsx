import type { ComponentProps } from "react";

import { cn } from "@/lib/utils";

const TONES = {
  secondary: "bg-secondary text-secondary-foreground",
  primary: "bg-primary text-primary-foreground",
};

export function CountBubble({
  tone = "secondary",
  className,
  ...props
}: ComponentProps<"span"> & { tone?: keyof typeof TONES }) {
  return (
    <span
      className={cn(
        "min-w-4 rounded-full px-1 text-center text-xs leading-4 font-medium",
        TONES[tone],
        className,
      )}
      {...props}
    />
  );
}
