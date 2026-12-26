import { useNow } from "@/hooks/use-now";
import { ago } from "@/lib/format";

export function Ago({ at }: { at: string | null | undefined }) {
  return ago(at, useNow());
}
