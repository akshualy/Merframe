use crate::lua::record::{FieldResult, LuaRecord};
use crate::shape::{FULL_NAME, GameScreen, GameScreenId, ScreenScript};

pub static RIVEN_DIALOG: GameScreen<DialogRiven> = GameScreen {
    id: GameScreenId::RivenDialog,
    function: "OnGiftRecipient",
    decode: dialog,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogRiven {
    pub mod_type: String,
    pub fingerprint: String,
}

fn dialog(script: &mut ScreenScript<'_>) -> FieldResult<Option<DialogRiven>> {
    let mut result = Err("ITEM");
    for local in script.records() {
        let Ok(item) = local.nested("ITEM") else {
            continue;
        };

        match DialogRiven::from_record(&item) {
            Ok(riven) if !riven.fingerprint.is_empty() => return Ok(Some(riven)),
            Ok(_) => result = Ok(None),
            Err(name) if result.is_err() => result = Err(name),
            Err(_) => {}
        }
    }

    result
}

impl DialogRiven {
    fn from_record(item: &LuaRecord<'_>) -> FieldResult<Self> {
        Ok(Self {
            mod_type: item.nested("StoreItemInfo")?.get(FULL_NAME)?,
            fingerprint: item.optional("UpgradeFingerprint")?.unwrap_or_default(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lua::tests::Heap;
    use crate::{ScreenReader, ScreenScriptShape};

    const MOD_TYPE: &str = "/Lotus/Upgrades/Mods/Randomized/PlayerMeleeWeaponRandomModRare";
    const ROLL: &str =
        "{\"compat\":\"/Lotus/Weapons/Corpus/Melee/KickAndPunch/KickPunchWeapon\",\"rerolls\":20}";

    fn dialog(fingerprint: Option<&str>) -> ScreenReader {
        Heap::with_scripts(|heap| {
            let info = [heap.text_field(FULL_NAME, MOD_TYPE)];
            let info = heap.table(&info);
            let mut item = vec![heap.table_field("StoreItemInfo", info)];
            item.extend(fingerprint.map(|text| heap.text_field("UpgradeFingerprint", text)));
            let item = heap.table(&item);
            let item = [heap.table_field("ITEM", item)];
            let local = heap.table(&item);
            let gift = heap.function_field(RIVEN_DIALOG.function, &[local]);
            vec![heap.table(&[gift])]
        })
        .screens()
    }

    #[test]
    fn linked_riven() {
        assert_eq!(
            dialog(Some(ROLL)).read(&RIVEN_DIALOG),
            Some(DialogRiven {
                mod_type: MOD_TYPE.to_owned(),
                fingerprint: ROLL.to_owned(),
            })
        );
    }

    #[test]
    fn veiled_riven() {
        for fingerprint in [None, Some("")] {
            assert_eq!(
                dialog(fingerprint).sample(&RIVEN_DIALOG),
                (None, ScreenScriptShape::Intact)
            );
        }
    }
}
