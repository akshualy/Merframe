use crate::lua::record::{FieldResult, LuaRecord};
use crate::relic::RELIC_SELECT;
use crate::shape::{FULL_NAME, GameScreen, GameScreenId, ScreenScript};

pub static RELIC_PICKER: GameScreen<RelicPicker> = GameScreen {
    id: GameScreenId::RelicPicker,
    function: RELIC_SELECT.function,
    decode: picker,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelicPick {
    pub handle: u64,
    pub relic_type: String,
}

impl RelicPick {
    fn from_record(local: &LuaRecord<'_>) -> FieldResult<Self> {
        Ok(Self {
            handle: local.get("Type")?,
            relic_type: local.get(FULL_NAME)?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelicPicker {
    pub selected: Option<RelicPick>,
}

fn picker(script: &mut ScreenScript<'_>) -> FieldResult<Option<RelicPicker>> {
    let mut selected = Ok(None);
    for local in script.records() {
        match RelicPick::from_record(&local) {
            Ok(pick) => {
                selected = Ok(Some(pick));
                break;
            }
            Err(FULL_NAME) => selected = Err(FULL_NAME),
            Err(_) => {}
        }
    }

    let selected = selected?;
    if selected.is_none() {
        script.pending();
    }

    Ok(Some(RelicPicker { selected }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lua::tests::Heap;
    use crate::{ScreenReader, ScreenScriptShape};

    const RELIC: &str = "/Lotus/Types/Game/Projections/T1VoidProjectionCalibanPrimeFBronze";
    const HANDLE: u64 = 0xc784_1df0;

    fn picker(selected: bool) -> ScreenReader {
        Heap::with_scripts(|heap| {
            let confirmed = heap.userdata_field("ThemedProjectionMgr_PrevProj", HANDLE);
            heap.global(confirmed);

            let fields = [
                heap.text_field(FULL_NAME, RELIC),
                heap.userdata_field("Type", HANDLE),
            ];
            let element = heap.table(if selected { &fields } else { &[] });
            let confirm = heap.function_field(RELIC_PICKER.function, &[element]);
            vec![heap.table(&[confirm])]
        })
        .screens()
    }

    #[test]
    fn selected_and_confirmed_relic() {
        let pick = RelicPick {
            handle: HANDLE,
            relic_type: RELIC.to_owned(),
        };
        assert_eq!(
            picker(true).read(&RELIC_PICKER),
            Some(RelicPicker {
                selected: Some(pick)
            })
        );
        assert_eq!(
            picker(false).sample(&RELIC_PICKER),
            (
                Some(RelicPicker { selected: None }),
                ScreenScriptShape::Pending
            )
        );
        assert_eq!(picker(false).confirmed_relic(), Some(HANDLE));
    }
}
