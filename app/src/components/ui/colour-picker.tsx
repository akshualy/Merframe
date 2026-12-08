import { useState } from "react";
import { HexColorPicker } from "react-colorful";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@/components/ui/popover";

const HEX_COLOUR = /^#?[0-9a-f]{6}$/i;

function ColourPicker({
  id,
  value,
  onChange,
}: {
  id: string;
  value: string;
  onChange: (colour: string) => void;
}) {
  const [typed, setTyped] = useState<string | null>(null);

  const typeHex = (text: string) => {
    const hex = text.trim();

    setTyped(text);
    if (HEX_COLOUR.test(hex)) {
      onChange(`#${hex.replace("#", "").toLowerCase()}`);
    }
  };

  return (
    <Popover onOpenChange={() => setTyped(null)}>
      <PopoverTrigger asChild>
        <Button id={id} variant="outline" className="justify-start">
          <span
            aria-hidden="true"
            className="size-4 shrink-0 rounded-sm border"
            style={{ background: value }}
          />
          {value}
        </Button>
      </PopoverTrigger>
      <PopoverContent align="start" className="flex w-60 flex-col gap-3 p-3">
        <HexColorPicker color={value} onChange={onChange} className="w-full!" />
        <Input
          aria-label="Hex colour"
          spellCheck={false}
          autoComplete="off"
          value={typed ?? value}
          onChange={(event) => typeHex(event.target.value)}
          onBlur={() => setTyped(null)}
        />
      </PopoverContent>
    </Popover>
  );
}

export { ColourPicker };
