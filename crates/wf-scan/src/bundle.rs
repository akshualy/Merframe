use wf_mem::MemoryReader;

use crate::lua::{LuaState, LuaTable, LuaValue};
use crate::shape::ScreenScript;

pub(crate) const REWARD_SCRIPT: &str = "OnVoidRewards";
pub(crate) const ELEMENTS: &str = "mElements";
const CLIP: &str = "mClipName";
const CLIP_NAME: &str = "RewardList.Item";
pub(crate) const FULL_NAME: &str = "FullName";
pub(crate) const QUANTITY: &str = "QuantityMultiplier";
pub const RELIC_REWARDS_SCRIPT: ScreenScript = ScreenScript {
    function: REWARD_SCRIPT,
    locals: &[&[ELEMENTS]],
    global: None,
};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RewardTile {
    pub slot: u8,
    pub item_type: String,
    pub store_item: String,
    pub count: u32,
}

fn clip_slot(clip: &str) -> Option<u8> {
    match clip.strip_prefix(CLIP_NAME)?.as_bytes() {
        [] => Some(1),
        [digit] if digit.is_ascii_digit() => Some(digit - b'0'),
        _ => None,
    }
}

fn tile<R: MemoryReader + ?Sized>(reader: &R, element: LuaTable) -> Option<RewardTile> {
    let slot = clip_slot(&element.text(reader, CLIP)?)?;
    let item_type = element.text(reader, FULL_NAME)?;
    let store_item = format!("/Lotus/StoreItems/{}", item_type.strip_prefix("/Lotus/")?);
    Some(RewardTile {
        slot,
        item_type,
        store_item,
        count: reward_count(reader, element),
    })
}

pub(crate) fn reward_count<R: MemoryReader + ?Sized>(reader: &R, element: LuaTable) -> u32 {
    element
        .field(reader, QUANTITY)
        .and_then(LuaValue::whole)
        .unwrap_or(1)
}

pub(crate) fn reward_elements<R: MemoryReader + ?Sized>(
    reader: &R,
    state: &LuaState,
    script: &mut Option<LuaTable>,
) -> Vec<LuaTable> {
    let Some(script) = state.cached_script(reader, REWARD_SCRIPT, script) else {
        return Vec::new();
    };
    script
        .locals(reader)
        .into_iter()
        .filter_map(|local| local.field(reader, ELEMENTS)?.table())
        .flat_map(|elements| elements.tables(reader))
        .collect()
}

pub fn reward_screen<R: MemoryReader + ?Sized>(
    reader: &R,
    state: &LuaState,
    script: &mut Option<LuaTable>,
) -> Vec<RewardTile> {
    let mut tiles: Vec<RewardTile> = reward_elements(reader, state, script)
        .into_iter()
        .filter_map(|element| tile(reader, element))
        .collect();
    tiles.sort_unstable();
    tiles.dedup();
    tiles
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lua::tests::{Heap, read_with};

    fn scan(tiles: &[(&str, &str)]) -> Vec<RewardTile> {
        let reader = Heap::with_scripts(|heap| {
            let elements: Vec<u64> = tiles
                .iter()
                .map(|(clip, path)| {
                    let element = [
                        heap.text_field(CLIP, clip),
                        heap.text_field(FULL_NAME, path),
                    ];
                    heap.table(&element)
                })
                .collect();
            let grid = heap.grid(ELEMENTS, &elements);
            let rewards = heap.function_field(REWARD_SCRIPT, &[grid]);
            vec![heap.table(&[rewards])]
        });
        read_with(&reader, reward_screen)
    }

    fn reward(slot: u8, path: &str) -> RewardTile {
        RewardTile {
            slot,
            item_type: format!("/Lotus/{path}"),
            store_item: format!("/Lotus/StoreItems/{path}"),
            count: 1,
        }
    }

    #[test]
    fn four_tiles_in_screen_order() {
        let tiles = scan(&[
            (
                "RewardList.Item3",
                "/Lotus/Types/Recipes/Components/FormaBlueprint",
            ),
            (
                "RewardList.Item1",
                "/Lotus/Types/Recipes/Weapons/VeloxPrimeBlueprint",
            ),
            (
                "RewardList.Item4",
                "/Lotus/Types/Recipes/Components/FormaBlueprint",
            ),
            (
                "RewardList.Item2",
                "/Lotus/Types/Recipes/WarframeRecipes/VorunaPrimeHelmetBlueprint",
            ),
        ]);
        assert_eq!(
            tiles,
            vec![
                reward(1, "Types/Recipes/Weapons/VeloxPrimeBlueprint"),
                reward(
                    2,
                    "Types/Recipes/WarframeRecipes/VorunaPrimeHelmetBlueprint"
                ),
                reward(3, "Types/Recipes/Components/FormaBlueprint"),
                reward(4, "Types/Recipes/Components/FormaBlueprint"),
            ]
        );
    }

    #[test]
    fn solo_screen() {
        assert_eq!(
            scan(&[(
                "RewardList.Item",
                "/Lotus/Types/Recipes/Components/FormaBlueprint"
            )]),
            vec![reward(1, "Types/Recipes/Components/FormaBlueprint")]
        );
    }

    #[test]
    fn element_of_another_list() {
        assert_eq!(
            scan(&[(
                "InventoryGrid.Item2",
                "/Lotus/Types/Recipes/Components/FormaBlueprint"
            )]),
            Vec::new()
        );
    }

    #[test]
    fn longer_clip_name() {
        assert_eq!(
            scan(&[(
                "RewardList.Item12",
                "/Lotus/Types/Recipes/Components/FormaBlueprint"
            )]),
            Vec::new()
        );
    }

    #[test]
    fn screen_closed() {
        assert_eq!(scan(&[]), Vec::new());
    }
}
