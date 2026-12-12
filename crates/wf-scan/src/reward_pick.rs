use wf_mem::MemoryReader;

use crate::bundle::{FULL_NAME, reward_count, reward_elements};
use crate::lua::{LuaState, LuaTable, LuaValue};

const PLAYER: &str = "mPlayerInfo";
const PLAYER_ID: &str = "Id";
const PLAYER_IS_LOCAL: &str = "IsLocal";
const PLAYER_CHOSEN_OWNER: &str = "ChosenRewardOwner";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickedRelicReward {
    pub item_type: String,
    pub count: u32,
}

pub fn picked_relic_reward<R: MemoryReader + ?Sized>(
    reader: &R,
    state: &LuaState,
    script: &mut Option<LuaTable>,
) -> Option<PickedRelicReward> {
    let players: Vec<(LuaTable, LuaTable)> = reward_elements(reader, state, script)
        .into_iter()
        .filter_map(|element| Some((element, element.field(reader, PLAYER)?.table()?)))
        .collect();
    let (own_element, local_player) = players.iter().find(|(_, player)| {
        player.field(reader, PLAYER_IS_LOCAL) == Some(LuaValue::Boolean(true))
    })?;
    let element = local_player
        .userdata_contents(reader, PLAYER_CHOSEN_OWNER)
        .and_then(|owner| {
            players.iter().find(|(_, player)| {
                player.userdata_contents(reader, PLAYER_ID).as_ref() == Some(&owner)
            })
        })
        .map_or(own_element, |(element, _)| element);

    Some(PickedRelicReward {
        item_type: element.text(reader, FULL_NAME)?,
        count: reward_count(reader, *element),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bundle::{ELEMENTS, QUANTITY, REWARD_SCRIPT};
    use crate::lua::tests::{Heap, read_with};

    const FORMA: &str = "/Lotus/Types/Recipes/Components/FormaBlueprint";
    const VELOX: &str = "/Lotus/Types/Recipes/Weapons/VeloxPrimeBlueprint";

    fn mongo_id(heap: &mut Heap, id: u8) -> u64 {
        let mut data = [0u8; 20];
        data[19] = id;
        heap.userdata(&data)
    }

    fn pick(own_choice: u8, forma_count: Option<f32>) -> Option<PickedRelicReward> {
        let reader = Heap::with_scripts(|heap| {
            let players = [(1, true, VELOX, None), (2, false, FORMA, forma_count)];
            let elements: Vec<u64> = players
                .into_iter()
                .map(|(id, local, path, count)| {
                    let player_id = mongo_id(heap, id);
                    let mut player = vec![
                        heap.userdata_field(PLAYER_ID, player_id),
                        heap.flag_field(PLAYER_IS_LOCAL, local),
                    ];
                    if local {
                        let chosen = mongo_id(heap, own_choice);
                        player.push(heap.userdata_field(PLAYER_CHOSEN_OWNER, chosen));
                    }

                    let player = heap.table(&player);
                    let mut element = vec![
                        heap.table_field(PLAYER, player),
                        heap.text_field(FULL_NAME, path),
                    ];
                    element.extend(count.map(|count| heap.number_field(QUANTITY, count)));
                    heap.table(&element)
                })
                .collect();
            let grid = heap.grid(ELEMENTS, &elements);
            let rewards = heap.function_field(REWARD_SCRIPT, &[grid]);
            vec![heap.table(&[rewards])]
        });
        read_with(&reader, picked_relic_reward)
    }

    #[test]
    fn own_reward_until_another_is_chosen() {
        let picked = |item_type: &str, count| {
            Some(PickedRelicReward {
                item_type: item_type.to_owned(),
                count,
            })
        };
        assert_eq!(pick(0, None), picked(VELOX, 1));
        assert_eq!(pick(2, None), picked(FORMA, 1));
        assert_eq!(pick(2, Some(2.0)), picked(FORMA, 2));
    }
}
