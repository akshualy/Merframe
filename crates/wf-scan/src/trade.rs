use crate::lua::record::{FieldResult, LuaRecord};
use crate::lua::{LuaTable, LuaValue};
use crate::shape::{
    CLIP, COUNT, ELEMENTS, FINGERPRINT, FULL_NAME, GameScreen, GameScreenId, NAME, ScreenScript,
};
use crate::upgrade::upgrade_fingerprint;

const COMPLETION: &str = "TradeBuddyDestroyed";
const PLATINUM: u32 = 5;
const MANDACHORD_SONG: u32 = 15;
const SIDE_CLIPS: [&str; 2] = ["PlayerTradeMenu.", "PartnerTradeMenu."];

pub static TRADE_SCREEN: GameScreen<TradeScreen> = GameScreen {
    id: GameScreenId::Trade,
    function: "AcceptTrade",
    decode: trade,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TradeSlot {
    pub name: String,
    pub item_type: Option<String>,
    pub count: u32,
    pub fingerprint: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TradeContents {
    pub partner: Option<String>,
    pub offered: Vec<TradeSlot>,
    pub received: Vec<TradeSlot>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TradeScreen {
    pub completed: bool,
    pub contents: Option<TradeContents>,
}

fn trade(script: &mut ScreenScript<'_>) -> FieldResult<Option<TradeScreen>> {
    let completed = completion(script)?;
    let contents = contents(script);
    Ok(Some(TradeScreen {
        completed,
        contents: script.partial(contents),
    }))
}

fn contents(script: &mut ScreenScript<'_>) -> FieldResult<Option<TradeContents>> {
    let mut partner = None;
    let mut sides = [None, None];
    let mut missing = ELEMENTS;

    for local in script.records() {
        if let Some(name) = script.partial(local.optional("PLAYER_NAME")) {
            partner = Some(name);
            continue;
        }

        let Ok(elements) = local.get::<LuaTable>(ELEMENTS) else {
            continue;
        };

        let mut rows = elements.records(script.reader).peekable();
        let side = rows.peek().and_then(|row| {
            let clip = row.get::<String>(CLIP).ok()?;
            SIDE_CLIPS
                .iter()
                .position(|prefix| clip.starts_with(prefix))
        });
        let Some(side) = side else {
            missing = CLIP;
            continue;
        };

        let mut slots = Vec::new();
        for row in rows {
            if let Some(slot) = slot(script, &row)? {
                slots.push(slot);
            }
        }

        sides[side] = Some(slots);
    }

    let [offered, received] = sides;
    let offered = offered.ok_or(missing)?;
    let received = received.ok_or(missing)?;
    if offered.is_empty() && received.is_empty() {
        script.pending();
        return Ok(None);
    }

    Ok(Some(TradeContents {
        partner,
        offered,
        received,
    }))
}

fn completion(script: &ScreenScript<'_>) -> FieldResult<bool> {
    let owner = script.table.record(script.reader).get(COMPLETION)?;
    script
        .upvalues(owner)
        .into_iter()
        .find_map(LuaValue::boolean)
        .ok_or(COMPLETION)
}

fn slot(script: &ScreenScript<'_>, row: &LuaRecord<'_>) -> FieldResult<Option<TradeSlot>> {
    let trade_type = row.optional::<u32>("TradeType")?;
    if trade_type == Some(MANDACHORD_SONG) {
        return Ok(None);
    }

    let name = row.optional(NAME)?;
    let count = row.optional(COUNT)?;
    if name.is_none() && count.is_none() {
        return Ok(None);
    }

    let item_type = row.optional(FULL_NAME)?;
    let fingerprint = row.optional::<String>(FINGERPRINT)?;
    let card = row.field("Card").and_then(LuaValue::table);

    if item_type.is_none()
        && (fingerprint.is_some()
            || card.is_some()
            || trade_type.is_some_and(|kind| kind != PLATINUM))
    {
        return Err(FULL_NAME);
    }

    Ok(Some(TradeSlot {
        name: name.ok_or(NAME)?,
        count: count.ok_or(COUNT)?,
        item_type,
        fingerprint: fingerprint.filter(|text| !text.is_empty()).or_else(|| {
            let upgrade = card?.record(script.reader).get("mUpgrade").ok()?;
            upgrade_fingerprint(script.reader, upgrade)
        }),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lua::tests::Heap;
    use crate::upgrade::fixtures::record;
    use crate::{ScreenReader, ScreenScriptShape};

    const ARCANE: &str = "/Lotus/Upgrades/CosmeticEnhancers/Offensive/OrbsOnResidualContact";
    const RIVEN: &str = "/Lotus/Upgrades/Mods/Randomized/LotusPistolRandomModRare";

    const EMPTY: Entry<'_> = ("", &[], 0.0);

    type Entry<'a> = (&'a str, &'a [(&'a str, &'a str)], f32);

    fn screen(own: &[Entry<'_>], partner: &[Entry<'_>], completed: bool) -> ScreenReader {
        Heap::with_scripts(|heap| {
            let mut grids = Vec::new();
            for (prefix, entries) in SIDE_CLIPS.into_iter().zip([own, partner]) {
                let mut elements = Vec::new();
                for (name, texts, count) in entries {
                    let mut fields = vec![heap.text_field(CLIP, &format!("{prefix}MenuEntry"))];
                    if !name.is_empty() {
                        fields.push(heap.text_field(NAME, name));
                    }

                    if *count > 0.0 {
                        fields.push(heap.number_field(COUNT, *count));
                    }

                    for (key, text) in *texts {
                        fields.push(heap.text_field(key, text));
                    }

                    elements.push(heap.table(&fields));
                }

                grids.push(heap.grid(ELEMENTS, &elements));
            }

            let args = [heap.text_field("PLAYER_NAME", "TestSquadA\u{e000}")];
            grids.push(heap.table(&args));
            let accept = heap.function_field(TRADE_SCREEN.function, &grids);
            let flag = heap.flag_function_field(COMPLETION, completed);
            vec![heap.table(&[accept, flag])]
        })
        .screens()
    }

    fn unread(completed: bool) -> TradeScreen {
        TradeScreen {
            completed,
            contents: None,
        }
    }

    #[test]
    fn arcanes_for_platinum() {
        let reader = screen(
            &[EMPTY, ("Platinum", &[], 84.0)],
            &[
                (
                    "Theorem Contagion",
                    &[(FULL_NAME, ARCANE), (FINGERPRINT, "{\"lvl\":3}")],
                    1.0,
                ),
                (
                    "Theorem Contagion",
                    &[(FULL_NAME, ARCANE), (FINGERPRINT, "")],
                    1.0,
                ),
                EMPTY,
            ],
            true,
        );
        assert_eq!(
            reader.read(&TRADE_SCREEN),
            Some(TradeScreen {
                completed: true,
                contents: Some(TradeContents {
                    partner: Some(String::from("TestSquadA\u{e000}")),
                    offered: vec![TradeSlot {
                        name: String::from("Platinum"),
                        item_type: None,
                        count: 84,
                        fingerprint: None,
                    }],
                    received: vec![
                        TradeSlot {
                            name: String::from("Theorem Contagion"),
                            item_type: Some(ARCANE.to_owned()),
                            count: 1,
                            fingerprint: Some(String::from("{\"lvl\":3}")),
                        },
                        TradeSlot {
                            name: String::from("Theorem Contagion"),
                            item_type: Some(ARCANE.to_owned()),
                            count: 1,
                            fingerprint: None,
                        },
                    ],
                }),
            })
        );
    }

    #[test]
    fn riven_card() {
        let roll = "{\"compat\":\"/Lotus/Weapons/Tenno/Pistol/HandCannon\",\"lvl\":8}";
        let reader = Heap::with_scripts(|heap| {
            let text = heap.blob(roll.as_bytes());
            let upgrade = heap.blob(&record(roll, Some(text)));
            let card = [heap.userdata_field("mUpgrade", upgrade)];
            let card = heap.table(&card);
            let riven = [
                heap.text_field(CLIP, "PlayerTradeMenu.MenuEntry"),
                heap.text_field(NAME, "Lex Riven Mod"),
                heap.text_field(FULL_NAME, RIVEN),
                heap.number_field(COUNT, 1.0),
                heap.table_field("Card", card),
            ];
            let riven = heap.table(&riven);
            let plat = [
                heap.text_field(CLIP, "PartnerTradeMenu.MenuEntry"),
                heap.text_field(NAME, "Platinum"),
                heap.number_field(COUNT, 170.0),
            ];
            let plat = heap.table(&plat);
            let grids = [heap.grid(ELEMENTS, &[riven]), heap.grid(ELEMENTS, &[plat])];
            let accept = heap.function_field(TRADE_SCREEN.function, &grids);
            let flag = heap.flag_function_field(COMPLETION, false);
            vec![heap.table(&[accept, flag])]
        })
        .screens();
        let contents = reader.read(&TRADE_SCREEN).unwrap().contents.unwrap();
        assert_eq!(
            contents.offered,
            [TradeSlot {
                name: String::from("Lex Riven Mod"),
                item_type: Some(RIVEN.to_owned()),
                count: 1,
                fingerprint: Some(roll.to_owned()),
            }]
        );
        assert_eq!(contents.received[0].fingerprint, None);
    }

    #[test]
    fn missing_completion_flag() {
        let reader = Heap::with_scripts(|heap| {
            let accept = heap.function_field(TRADE_SCREEN.function, &[]);
            vec![heap.table(&[accept])]
        })
        .screens();
        assert_eq!(
            reader.sample(&TRADE_SCREEN),
            (None, ScreenScriptShape::Changed(COMPLETION))
        );
    }

    #[test]
    fn mandachord_song_is_left_out() {
        let reader = Heap::with_scripts(|heap| {
            let song = [
                heap.text_field(CLIP, "PlayerTradeMenu.MenuEntry"),
                heap.text_field(NAME, "Song 1"),
                heap.number_field("TradeType", 15.0),
            ];
            let platinum = [
                heap.text_field(CLIP, "PartnerTradeMenu.MenuEntry"),
                heap.text_field(NAME, "Platinum"),
                heap.number_field(COUNT, 20.0),
                heap.number_field("TradeType", 5.0),
            ];
            let rows = [heap.table(&song), heap.table(&platinum)];
            let grids = rows.map(|row| heap.grid(ELEMENTS, &[row]));
            let accept = heap.function_field(TRADE_SCREEN.function, &grids);
            let flag = heap.flag_function_field(COMPLETION, true);
            vec![heap.table(&[accept, flag])]
        })
        .screens();
        let (trade, shape) = reader.sample(&TRADE_SCREEN);
        let trade = trade.unwrap();
        assert_eq!(shape, ScreenScriptShape::Intact);
        assert!(trade.completed);

        let contents = trade.contents.unwrap();
        assert_eq!(contents.offered, []);
        assert_eq!(contents.received[0].count, 20);
    }

    #[test]
    fn open_trade() {
        let (trade, shape) =
            screen(&[("Platinum", &[], 84.0)], &[EMPTY], false).sample(&TRADE_SCREEN);
        assert_eq!(shape, ScreenScriptShape::Intact);
        assert!(!trade.unwrap().completed);
        assert_eq!(
            screen(&[EMPTY], &[EMPTY], false).sample(&TRADE_SCREEN),
            (Some(unread(false)), ScreenScriptShape::Pending)
        );
    }

    #[test]
    fn partial_trade_has_no_contents() {
        let unnamed: Entry<'_> = ("", &[], 2.0);
        let uncounted: Entry<'_> = ("Platinum", &[], 0.0);
        let untyped: Entry<'_> = ("Theorem Contagion", &[(FINGERPRINT, "")], 1.0);

        for (partner, field) in [
            (&[EMPTY, unnamed][..], NAME),
            (&[EMPTY, uncounted], COUNT),
            (&[untyped], FULL_NAME),
            (&[], CLIP),
        ] {
            assert_eq!(
                screen(&[("Platinum", &[], 12.0)], partner, true).sample(&TRADE_SCREEN),
                (Some(unread(true)), ScreenScriptShape::Changed(field))
            );
        }
    }
}
