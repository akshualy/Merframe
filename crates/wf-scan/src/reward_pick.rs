use crate::bundle::{RELIC_REWARDS, reward_elements};
use crate::lua::record::{FieldResult, LuaRecord};
use crate::shape::{FULL_NAME, GameScreen, GameScreenId, ID, ScreenScript};

pub static REWARD_PICK: GameScreen<PickedRelicReward> = GameScreen {
    id: GameScreenId::RewardPick,
    function: RELIC_REWARDS.function,
    decode: picked_reward,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickedRelicReward {
    pub item_type: String,
    pub count: u32,
}

impl PickedRelicReward {
    pub(crate) fn from_record(row: &LuaRecord<'_>) -> FieldResult<Self> {
        Ok(Self {
            item_type: row.get(FULL_NAME)?,
            count: row.optional("QuantityMultiplier")?.unwrap_or(1),
        })
    }
}

fn picked_reward(script: &mut ScreenScript<'_>) -> FieldResult<Option<PickedRelicReward>> {
    let rows = reward_elements(script)?;
    let players: Vec<_> = rows
        .iter()
        .filter_map(|row| Some((row, row.nested("mPlayerInfo").ok()?)))
        .collect();

    if !rows.is_empty() && players.is_empty() {
        return Err("mPlayerInfo");
    }

    let mut local = None;
    for (row, player) in &players {
        if player.optional("IsLocal")? == Some(true) {
            local = Some((row, player));
            break;
        }
    }

    let Some((own, player)) = local else {
        script.pending();
        return Ok(None);
    };

    let chosen = player.userdata("ChosenRewardOwner")?;
    let mut reward = own;
    for (row, player) in &players {
        if player.userdata(ID)? == chosen {
            reward = row;
            break;
        }
    }

    PickedRelicReward::from_record(reward).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ScreenScriptShape;
    use crate::lua::tests::Heap;
    use crate::shape::ELEMENTS;

    const FORMA: &str = "/Lotus/Types/Recipes/Components/FormaBlueprint";
    const VELOX: &str = "/Lotus/Types/Recipes/Weapons/VeloxPrimeBlueprint";

    fn mongo_id(heap: &mut Heap, id: u8) -> u64 {
        let mut data = [0u8; 20];
        data[19] = id;
        heap.userdata(&data)
    }

    fn pick(
        own_choice: Option<u8>,
        forma_count: Option<f32>,
    ) -> (Option<PickedRelicReward>, ScreenScriptShape) {
        let reader = Heap::with_scripts(|heap| {
            let players = [(1, true, VELOX, None), (2, false, FORMA, forma_count)];
            let elements: Vec<u64> = players
                .into_iter()
                .map(|(id, local, path, count)| {
                    let player_id = mongo_id(heap, id);
                    let mut player = vec![heap.userdata_field(ID, player_id)];

                    if local {
                        player.push(heap.flag_field("IsLocal", true));
                        if let Some(owner) = own_choice {
                            let chosen = mongo_id(heap, owner);
                            player.push(heap.userdata_field("ChosenRewardOwner", chosen));
                        }
                    }

                    let player = heap.table(&player);
                    let mut element = vec![
                        heap.table_field("mPlayerInfo", player),
                        heap.text_field(FULL_NAME, path),
                    ];
                    element
                        .extend(count.map(|count| heap.number_field("QuantityMultiplier", count)));
                    heap.table(&element)
                })
                .collect();
            let grid = heap.grid(ELEMENTS, &elements);
            let rewards = heap.function_field(RELIC_REWARDS.function, &[grid]);
            vec![heap.table(&[rewards])]
        })
        .screens();
        reader.sample(&REWARD_PICK)
    }

    #[test]
    fn own_reward_until_another_is_chosen() {
        let picked = |item_type: &str, count| {
            Some(PickedRelicReward {
                item_type: item_type.to_owned(),
                count,
            })
        };
        assert_eq!(pick(Some(0), None).0, picked(VELOX, 1));
        assert_eq!(pick(Some(2), None).0, picked(FORMA, 1));
        assert_eq!(pick(Some(2), Some(2.0)).0, picked(FORMA, 2));
        assert_eq!(
            pick(None, None),
            (None, ScreenScriptShape::Changed("ChosenRewardOwner"))
        );
    }
}
