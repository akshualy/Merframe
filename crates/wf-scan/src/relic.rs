use crate::lua::record::{FieldResult, LuaRecord};
use crate::lua::{LuaTable, LuaValue};
use crate::shape::{FULL_NAME, GRID_ELEMENTS, GameScreen, GameScreenId, ScreenScript};

const CATEGORIES: &str = "mUnfilteredCategories";
const SELECTED_CALLBACK: &str = "mOnSelectedCallback";
const ERAS: [&str; 5] = ["VoidT1", "VoidT2", "VoidT3", "VoidT4", "VoidT5"];

pub static RELIC_SELECT: GameScreen<RelicSelectScreen> = GameScreen {
    id: GameScreenId::RelicSelect,
    function: "OnConfirmEquipProjection",
    decode: select,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelicScreen {
    Era(&'static str),
    AnyEra,
    Orbiter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RelicSelectScreen {
    pub offered: Option<RelicScreen>,
    pub void_traces: Option<u32>,
}

fn select(script: &mut ScreenScript<'_>) -> FieldResult<Option<RelicSelectScreen>> {
    let grid = script
        .records()
        .find(|local| local.field(CATEGORIES).is_some())
        .ok_or(CATEGORIES)?;
    let offered = script.partial(screen_of(script, &grid));
    let void_traces = script.partial(void_traces(script, &grid));
    if let Err(name) = grid.get::<LuaTable>(GRID_ELEMENTS) {
        script.missing(name);
    }

    Ok(Some(RelicSelectScreen {
        offered,
        void_traces,
    }))
}

fn screen_of(script: &ScreenScript<'_>, grid: &LuaRecord<'_>) -> FieldResult<Option<RelicScreen>> {
    let mut categories: Vec<u32> = grid
        .get::<LuaTable>(CATEGORIES)?
        .records(script.reader)
        .map(|entry| entry.get("Category"))
        .collect::<FieldResult<_>>()?;
    categories.sort_unstable();

    match categories.as_slice() {
        [1] => {
            let mut relics = grid
                .get::<LuaTable>(GRID_ELEMENTS)?
                .records(script.reader)
                .peekable();
            if relics.peek().is_none() {
                return Ok(None);
            }

            let relic = relics
                .find_map(|row| row.get::<String>(FULL_NAME).ok())
                .ok_or(FULL_NAME)?;
            Ok(era(&relic).map(RelicScreen::Era))
        }
        [0, 1, 2, 3, 4] => Ok(Some(RelicScreen::AnyEra)),
        [0, 1, 2, 3, 4, 5] => Ok(Some(RelicScreen::Orbiter)),
        _ => Ok(None),
    }
}

fn era(relic: &str) -> Option<&'static str> {
    let era = relic
        .strip_prefix("/Lotus/Types/Game/Projections/T")?
        .chars()
        .next()?
        .to_digit(10)?;
    let index = usize::try_from(era).ok()?.checked_sub(1)?;
    ERAS.get(index).copied()
}

fn void_traces(script: &ScreenScript<'_>, grid: &LuaRecord<'_>) -> FieldResult<Option<u32>> {
    let Some(callback) = grid.optional(SELECTED_CALLBACK)? else {
        return Ok(None);
    };

    let last = script
        .upvalues(callback)
        .into_iter()
        .rfind(|upvalue| matches!(upvalue, LuaValue::Number(_)));
    Ok(last.and_then(LuaValue::whole))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lua::tests::Heap;
    use crate::{ScreenReader, ScreenScriptShape};

    const MESO: &str = "/Lotus/Types/Game/Projections/T2VoidProjectionVorunaPrimeCGold";
    const REQUIEM: &str = "/Lotus/Types/Game/Projections/T5VoidProjectionImmortalOmniA";

    fn game(categories: &[u8], relics: &[&str]) -> ScreenReader {
        Heap::with_scripts(|heap| {
            let entries: Vec<u64> = categories
                .iter()
                .map(|category| {
                    let field = heap.number_field("Category", f32::from(*category));
                    heap.table(&[field])
                })
                .collect();
            let elements: Vec<u64> = relics
                .iter()
                .map(|relic| {
                    if relic.is_empty() {
                        return heap.table(&[]);
                    }

                    let field = heap.text_field(FULL_NAME, relic);
                    heap.table(&[field])
                })
                .collect();
            let categories = heap.list(&entries);
            let elements = heap.list(&elements);
            let fields = [
                heap.table_field(CATEGORIES, categories),
                heap.table_field(GRID_ELEMENTS, elements),
            ];
            let grid = heap.table(&fields);
            let confirm = heap.function_field(RELIC_SELECT.function, &[grid]);
            vec![heap.table(&[confirm])]
        })
        .screens()
    }

    fn offered(categories: &[u8], relics: &[&str]) -> Option<RelicScreen> {
        game(categories, relics).read(&RELIC_SELECT)?.offered
    }

    #[test]
    fn single_era_is_named_by_its_relics() {
        assert_eq!(offered(&[1], &[MESO]), Some(RelicScreen::Era("VoidT2")));
        assert_eq!(offered(&[1], &[REQUIEM]), Some(RelicScreen::Era("VoidT5")));
        assert_eq!(
            offered(&[1], &["/Lotus/Types/Items/MiscItems/Filler"]),
            None
        );
    }

    #[test]
    fn categories_name_the_screen() {
        assert_eq!(offered(&[3, 0, 1, 4, 2], &[]), Some(RelicScreen::AnyEra));
        assert_eq!(
            offered(&[0, 1, 2, 3, 4, 5], &[]),
            Some(RelicScreen::Orbiter)
        );
        assert_eq!(offered(&[0, 1], &[MESO]), None);
    }

    #[test]
    fn unnamed_relic_after_redraw() {
        let shape = |rows: &[&str]| game(&[1], rows).shape(&RELIC_SELECT);
        assert_eq!(shape(&[""]), ScreenScriptShape::Changed(FULL_NAME));
        assert_eq!(shape(&["", MESO]), ScreenScriptShape::Intact);
        assert_eq!(shape(&[]), ScreenScriptShape::Intact);
    }

    #[test]
    fn void_traces_without_readable_categories() {
        let sample = |numbers: &[f32]| {
            Heap::with_scripts(|heap| {
                let fields = [
                    heap.number_field(CATEGORIES, 1.0),
                    heap.numbers_function_field(SELECTED_CALLBACK, numbers),
                ];
                let grid = heap.table(&fields);
                let confirm = heap.function_field(RELIC_SELECT.function, &[grid]);
                vec![heap.table(&[confirm])]
            })
            .screens()
            .sample(&RELIC_SELECT)
        };
        let expected = |void_traces| {
            let screen = RelicSelectScreen {
                offered: None,
                void_traces,
            };
            (Some(screen), ScreenScriptShape::Changed(CATEGORIES))
        };

        assert_eq!(sample(&[8123.25, 2.0, 430.0]), expected(Some(430)));
        assert_eq!(sample(&[]), expected(None));
    }
}
