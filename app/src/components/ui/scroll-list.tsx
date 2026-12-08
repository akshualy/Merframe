import type * as React from "react";

import { cn } from "@/lib/utils";

export function ScrollList({
  className,
  ...props
}: React.ComponentProps<"ul">) {
  return (
    <ul
      className={cn(
        "-mr-2 flex max-h-96 flex-col gap-1 overflow-y-auto pr-2",
        className,
      )}
      {...props}
    />
  );
}
