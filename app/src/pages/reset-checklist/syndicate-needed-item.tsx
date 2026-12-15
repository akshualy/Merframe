import type { ReactNode } from "react";
import { ItemImage } from "@/components/item-image";
import type { SyndicateNeededItem } from "@/types";

export function SyndicateNeededItemLabel({
  item,
  children,
}: {
  item: SyndicateNeededItem;
  children: ReactNode;
}) {
  return (
    <span className="inline-flex items-center gap-1">
      <ItemImage
        imageName={item.image_name}
        size={16}
        className="bg-transparent"
      />
      {children}
    </span>
  );
}
