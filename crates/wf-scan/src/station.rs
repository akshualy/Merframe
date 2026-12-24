use crate::lua::record::FieldResult;
use crate::shape::{FINGERPRINT, GameScreen, GameScreenId, ID, ScreenScript};

const CARD_CLIP: &str = "ClipName";
const CHOICE: &str = "OmegaRerollChoice";

pub static RIVEN_STATION: GameScreen<StationRiven> = GameScreen {
    id: GameScreenId::RivenStation,
    function: "OnOmegaRerollCommitted",
    decode: station,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StationRiven {
    pub item_id: String,
    pub shown: String,
    pub offered: Option<String>,
}

fn station(script: &mut ScreenScript<'_>) -> FieldResult<Option<StationRiven>> {
    let mut missing = CARD_CLIP;
    for local in script.locals() {
        let mut shown = None;
        let mut offered = None;
        for card in local.records(script.reader) {
            match card.get::<String>(CARD_CLIP).as_deref() {
                Ok("Choice1") => shown = Some(card.get(FINGERPRINT)),
                Ok("Choice2") => offered = Some(card.get(FINGERPRINT)),
                _ => {}
            }
        }

        match shown {
            Some(Ok(shown)) => {
                let choice = script.shared(CHOICE)?;
                return Ok(Some(StationRiven {
                    item_id: choice.record(script.reader).get(ID)?,
                    shown,
                    offered: offered.transpose()?,
                }));
            }
            Some(Err(name)) => missing = name,
            None => {}
        }
    }

    Err(missing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lua::tests::Heap;

    fn station(cards: &[(&str, &str)]) -> Option<StationRiven> {
        Heap::with_scripts(|heap| {
            let choice = [heap.text_field(ID, "67b8145f6fae460f420380bd")];
            let choice = heap.table(&choice);
            let choice = heap.table_field(CHOICE, choice);
            heap.shared.push(choice);

            let cards: Vec<u64> = cards
                .iter()
                .map(|(clip, fingerprint)| {
                    let mut card = vec![heap.text_field(CARD_CLIP, clip)];
                    if !fingerprint.is_empty() {
                        card.push(heap.text_field(FINGERPRINT, fingerprint));
                    }

                    heap.table(&card)
                })
                .collect();
            let cards = heap.list(&cards);
            let other = heap.table(&[]);
            let committed = heap.function_field(RIVEN_STATION.function, &[other, cards]);
            vec![heap.table(&[committed])]
        })
        .screens()
        .read(&RIVEN_STATION)
    }

    #[test]
    fn shown_and_offered_rolls() {
        let uncycled = StationRiven {
            item_id: "67b8145f6fae460f420380bd".to_owned(),
            shown: "{\"rerolls\":3}".to_owned(),
            offered: None,
        };
        let shown = ("Choice1", "{\"rerolls\":3}");
        let offered = ("Choice2", "{\"rerolls\":3,\"buffs\":[]}");
        assert_eq!(station(&[shown]), Some(uncycled.clone()));
        assert_eq!(
            station(&[shown, offered]),
            Some(StationRiven {
                offered: Some(offered.1.to_owned()),
                ..uncycled
            })
        );
        assert_eq!(station(&[shown, ("Choice2", "")]), None);
    }
}
