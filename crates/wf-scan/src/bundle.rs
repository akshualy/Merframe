use crate::lua::LuaTable;
use crate::lua::record::{FieldResult, LuaRecord};
use crate::reward_pick::PickedRelicReward;
use crate::shape::{CLIP, ELEMENTS, FULL_NAME, GameScreen, GameScreenId, ScreenScript};

pub static RELIC_REWARDS: GameScreen<Vec<RewardTile>> = GameScreen {
    id: GameScreenId::RelicRewards,
    function: "OnVoidRewards",
    decode: rewards,
};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RewardTile {
    pub slot: u8,
    pub item_type: String,
    pub store_item: String,
    pub count: u32,
}

fn clip_slot(clip: &str) -> Option<u8> {
    match clip.strip_prefix("RewardList.Item")?.as_bytes() {
        [] => Some(1),
        [digit] if digit.is_ascii_digit() => Some(digit - b'0'),
        _ => None,
    }
}

pub(crate) fn reward_elements<'a>(script: &ScreenScript<'a>) -> FieldResult<Vec<LuaRecord<'a>>> {
    let mut lists = script
        .records()
        .filter_map(|row| row.get::<LuaTable>(ELEMENTS).ok())
        .peekable();
    lists.peek().ok_or(ELEMENTS)?;

    Ok(lists.flat_map(|list| list.records(script.reader)).collect())
}

fn rewards(script: &mut ScreenScript<'_>) -> FieldResult<Option<Vec<RewardTile>>> {
    let mut tiles = Vec::new();
    let mut missing = None;
    for row in reward_elements(script)? {
        let Some(clip) = row.optional::<String>(CLIP)? else {
            if row.field(FULL_NAME).is_some() {
                missing = Some(CLIP);
            }

            continue;
        };

        let Some(slot) = clip_slot(&clip) else {
            continue;
        };

        let reward = match PickedRelicReward::from_record(&row) {
            Ok(reward) => reward,
            Err(FULL_NAME) => {
                missing = Some(FULL_NAME);
                continue;
            }
            Err(name) => return Err(name),
        };

        let Some(path) = reward.item_type.strip_prefix("/Lotus/") else {
            continue;
        };

        tiles.push(RewardTile {
            slot,
            store_item: format!("/Lotus/StoreItems/{path}"),
            item_type: reward.item_type,
            count: reward.count,
        });
    }

    if tiles.is_empty() {
        if let Some(name) = missing {
            return Err(name);
        }

        script.pending();
        return Ok(None);
    }

    tiles.sort_unstable();
    tiles.dedup();
    Ok(Some(tiles))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ScreenScriptShape;
    use crate::lua::tests::Heap;

    const FORMA: &str = "Types/Recipes/Components/FormaBlueprint";
    const VELOX: &str = "Types/Recipes/Weapons/VeloxPrimeBlueprint";

    fn scan(tiles: &[(&str, &str)]) -> (Option<Vec<RewardTile>>, ScreenScriptShape) {
        Heap::with_scripts(|heap| {
            let elements: Vec<u64> = tiles
                .iter()
                .map(|(clip, path)| {
                    let mut element = Vec::new();
                    if !path.is_empty() {
                        element.push(heap.text_field(FULL_NAME, &format!("/Lotus/{path}")));
                    }

                    if !clip.is_empty() {
                        element.push(heap.text_field(CLIP, clip));
                    }

                    heap.table(&element)
                })
                .collect();
            let grid = heap.grid(ELEMENTS, &elements);
            let rewards = heap.function_field(RELIC_REWARDS.function, &[grid]);
            vec![heap.table(&[rewards])]
        })
        .screens()
        .sample(&RELIC_REWARDS)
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
    fn tiles_in_screen_order() {
        let (tiles, _) = scan(&[
            ("RewardList.Item3", FORMA),
            ("InventoryGrid.Item4", FORMA),
            ("RewardList.Item", VELOX),
            ("RewardList.Item12", FORMA),
            ("RewardList.Item2", FORMA),
        ]);
        assert_eq!(
            tiles,
            Some(vec![reward(1, VELOX), reward(2, FORMA), reward(3, FORMA)])
        );
    }

    #[test]
    fn loading_tile_keeps_the_others() {
        let loading = ("RewardList.Item2", "");
        assert_eq!(
            scan(&[("RewardList.Item", VELOX), loading]),
            (Some(vec![reward(1, VELOX)]), ScreenScriptShape::Intact)
        );
        assert_eq!(
            scan(&[loading]),
            (None, ScreenScriptShape::Changed(FULL_NAME))
        );
    }

    #[test]
    fn no_tiles_yet() {
        assert_eq!(scan(&[]), (None, ScreenScriptShape::Pending));
        assert_eq!(
            scan(&[("", FORMA)]),
            (None, ScreenScriptShape::Changed(CLIP))
        );
    }
}
