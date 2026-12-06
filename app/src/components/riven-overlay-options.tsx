import { SelectField } from "@/components/option-select";
import { SwitchField } from "@/components/ui/switch";
import type { RivenOverlayRecommendation, Settings } from "@/types";

const RECOMMENDATIONS: { value: RivenOverlayRecommendation; label: string }[] =
  [
    { value: "all", label: "All rolls" },
    { value: "single", label: "One roll" },
    { value: "hidden", label: "Hidden" },
  ];

export function RivenOverlayOptions({
  settings,
  disabled,
  update,
}: {
  settings: Settings;
  disabled: boolean;
  update: (next: Partial<Settings>) => void;
}) {
  return (
    <>
      <SelectField
        id="riven-recommendation"
        label="Stat recommendation"
        inline
        value={settings.overlay_riven_recommendation}
        options={RECOMMENDATIONS}
        disabled={disabled}
        onChange={(value) => update({ overlay_riven_recommendation: value })}
        size="sm"
        className="w-32"
      />
      <SwitchField
        id="riven-market-listings"
        label="Market listings"
        checked={settings.overlay_riven_market_listings}
        disabled={disabled}
        onChange={(checked) =>
          update({ overlay_riven_market_listings: checked })
        }
      />
      <SwitchField
        id="riven-trash-price"
        label="Trash price"
        checked={settings.overlay_riven_trash_price}
        disabled={disabled}
        onChange={(checked) => update({ overlay_riven_trash_price: checked })}
      />
      <SwitchField
        id="riven-split"
        label="Split while you choose a roll"
        checked={settings.overlay_riven_split}
        disabled={disabled}
        onChange={(checked) => update({ overlay_riven_split: checked })}
      />
    </>
  );
}
