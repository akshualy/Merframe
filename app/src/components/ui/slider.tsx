"use client";

import { Slider as SliderPrimitive } from "radix-ui";
import type * as React from "react";
import { useState } from "react";
import { Label } from "@/components/ui/label";
import { cn } from "@/lib/utils";

function Slider({
  className,
  ...props
}: React.ComponentProps<typeof SliderPrimitive.Root>) {
  return (
    <SliderPrimitive.Root
      data-slot="slider"
      className={cn(
        "relative flex w-full touch-none items-center select-none data-[disabled]:cursor-not-allowed data-[disabled]:opacity-50",
        className,
      )}
      {...props}
    >
      <SliderPrimitive.Track
        data-slot="slider-track"
        className="bg-input/30 relative h-1.5 w-full grow overflow-hidden rounded-full border"
      >
        <SliderPrimitive.Range
          data-slot="slider-range"
          className="bg-primary absolute h-full"
        />
      </SliderPrimitive.Track>
      <SliderPrimitive.Thumb
        data-slot="slider-thumb"
        className="border-primary bg-background focus-visible:ring-ring/50 block size-4 shrink-0 cursor-pointer rounded-full border shadow-xs transition-[color,box-shadow] outline-none focus-visible:ring-[3px] disabled:pointer-events-none"
      />
    </SliderPrimitive.Root>
  );
}

function CommittedSlider({
  id,
  label,
  value,
  min,
  max,
  step,
  unit = "",
  disabled,
  className,
  readoutClassName,
  onCommit,
}: {
  id: string;
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  unit?: string;
  disabled: boolean;
  className: string;
  readoutClassName: string;
  onCommit: (value: number) => void;
}) {
  const [dragged, setDragged] = useState<number | null>(null);
  const shown = dragged ?? value;
  return (
    <div className="flex items-center gap-3">
      <Label htmlFor={id} className="text-sm">
        {label}
      </Label>
      <Slider
        id={id}
        className={className}
        min={min}
        max={max}
        step={step}
        value={[shown]}
        disabled={disabled}
        onValueChange={([next = shown]) => setDragged(next)}
        onValueCommit={([next = shown]) => {
          setDragged(null);
          onCommit(next);
        }}
      />
      <span className={cn("text-muted-foreground text-sm", readoutClassName)}>
        {shown}
        {unit}
      </span>
    </div>
  );
}

export { CommittedSlider, Slider };
