import { GameIcon, type GameIconName } from "@/components/game-icon";
import { ItemImage } from "@/components/item-image";
import type { LarvlingWeapon, ProgenitorElement } from "@/types";

const ELEMENT_ICONS: Record<ProgenitorElement, GameIconName> = {
  Impact: "damage-impact",
  Heat: "damage-heat",
  Cold: "damage-cold",
  Electricity: "damage-electricity",
  Toxin: "damage-toxin",
  Magnetic: "damage-magnetic",
  Radiation: "damage-radiation",
};

export function LarvlingOverlay({ larvling }: { larvling: LarvlingWeapon }) {
  return (
    <div className="flex items-center gap-3">
      <ItemImage imageName={larvling.weapon.image_name} size={48} />
      <span className="flex min-w-0 flex-col">
        <span className="text-primary truncate text-base font-bold">
          {larvling.weapon.name}
        </span>
        <span className="text-sm">
          {larvling.owned
            ? "You already own this weapon"
            : "You don't own this weapon"}
        </span>
        <span className="text-sm">
          {larvling.mastered ? "Mastered" : "Not mastered"}
        </span>
        {larvling.bonuses.length > 0 && (
          <span className="flex flex-wrap gap-x-3 text-sm">
            {larvling.bonuses.map((bonus, index) => (
              <span
                // biome-ignore lint/suspicious/noArrayIndexKey: copies can share a roll and are never reordered
                key={index}
                className="flex items-center gap-1"
              >
                <GameIcon name={ELEMENT_ICONS[bonus.element]} size={18} />
                {bonus.element} {bonus.percent}%
              </span>
            ))}
          </span>
        )}
      </span>
    </div>
  );
}
