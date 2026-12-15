use wf_mem::MemoryReader;

use crate::equip::MANAGER_SCRIPT;
use crate::lua::{LuaState, LuaTable, LuaValue};
use crate::shape::ScreenScript;

const CATEGORIES: &str = "mUnfilteredCategories";
const CATEGORY: &str = "Category";
const ELEMENTS: &str = "mUnfilteredElements";
const FULL_NAME: &str = "FullName";
const SELECTED_CALLBACK: &str = "mOnSelectedCallback";
const RELIC_PREFIX: &str = "/Lotus/Types/Game/Projections/T";
const ERAS: [&str; 5] = ["VoidT1", "VoidT2", "VoidT3", "VoidT4", "VoidT5"];
pub const RELIC_SELECT_SCRIPT: ScreenScript = ScreenScript {
    function: MANAGER_SCRIPT,
    locals: &[&[CATEGORIES, ELEMENTS]],
    global: None,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelicScreen {
    Era(&'static str),
    AnyEra,
    Orbiter,
}

fn categories<R: MemoryReader + ?Sized>(reader: &R, grid: LuaTable) -> Option<Vec<u32>> {
    let entries = grid.field(reader, CATEGORIES)?.table()?.tables(reader);
    if entries.is_empty() {
        return None;
    }

    let mut categories: Vec<u32> = entries
        .into_iter()
        .map(|entry| entry.field(reader, CATEGORY)?.whole())
        .collect::<Option<_>>()?;
    categories.sort_unstable();
    Some(categories)
}

fn offered_era<R: MemoryReader + ?Sized>(reader: &R, grid: LuaTable) -> Option<&'static str> {
    let relic = grid
        .field(reader, ELEMENTS)?
        .table()?
        .tables(reader)
        .into_iter()
        .find_map(|element| element.text(reader, FULL_NAME))?;
    let era = relic
        .strip_prefix(RELIC_PREFIX)?
        .chars()
        .next()?
        .to_digit(10)?;
    let index = usize::try_from(era).ok()?.checked_sub(1)?;
    ERAS.get(index).copied()
}

fn screen_of<R: MemoryReader + ?Sized>(reader: &R, grid: LuaTable) -> Option<RelicScreen> {
    match categories(reader, grid)?.as_slice() {
        [1] => offered_era(reader, grid).map(RelicScreen::Era),
        [0, 1, 2, 3, 4] => Some(RelicScreen::AnyEra),
        [0, 1, 2, 3, 4, 5] => Some(RelicScreen::Orbiter),
        _ => None,
    }
}

fn void_traces<R: MemoryReader + ?Sized>(reader: &R, grid: LuaTable) -> Option<u32> {
    grid.field(reader, SELECTED_CALLBACK)?
        .function()?
        .upvalues(reader)
        .into_iter()
        .rfind(|upvalue| matches!(upvalue, LuaValue::Number(_)))?
        .whole()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RelicSelectScreen {
    pub offered: Option<RelicScreen>,
    pub void_traces: Option<u32>,
}

impl RelicSelectScreen {
    pub fn read<R: MemoryReader + ?Sized>(
        reader: &R,
        state: &LuaState,
        script: &mut Option<LuaTable>,
    ) -> Option<Self> {
        let grid = state
            .cached_script(reader, MANAGER_SCRIPT, script)?
            .locals(reader)
            .into_iter()
            .find(|local| local.field(reader, CATEGORIES).is_some())?;
        Some(Self {
            offered: screen_of(reader, grid),
            void_traces: void_traces(reader, grid),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::FakeReader;
    use crate::lua::tests::{Heap, located};

    fn game(categories: &[u8], relics: &[&str]) -> FakeReader {
        Heap::with_scripts(|heap| {
            let entries: Vec<u64> = categories
                .iter()
                .map(|category| {
                    let field = heap.number_field(CATEGORY, f32::from(*category));
                    heap.table(&[field])
                })
                .collect();
            let elements: Vec<u64> = relics
                .iter()
                .map(|relic| {
                    let field = heap.text_field(FULL_NAME, relic);
                    heap.table(&[field])
                })
                .collect();
            let categories = heap.list(&entries);
            let elements = heap.list(&elements);
            let fields = [
                heap.table_field(CATEGORIES, categories),
                heap.table_field(ELEMENTS, elements),
            ];
            let grid = heap.table(&fields);
            let confirm = heap.function_field(MANAGER_SCRIPT, &[grid]);
            vec![heap.table(&[confirm])]
        })
    }

    fn scan(categories: &[u8], relics: &[&str]) -> Option<RelicScreen> {
        let reader = game(categories, relics);
        offered(&reader)
    }

    fn offered(reader: &FakeReader) -> Option<RelicScreen> {
        RelicSelectScreen::read(reader, &located(reader), &mut None)?.offered
    }

    fn traces(reader: &FakeReader) -> Option<u32> {
        RelicSelectScreen::read(reader, &located(reader), &mut None)?.void_traces
    }

    const MESO: &str = "/Lotus/Types/Game/Projections/T2VoidProjectionVorunaPrimeCGold";
    const AXI: &str = "/Lotus/Types/Game/Projections/T4VoidProjectionCalibanPrimeFBronze";
    const REQUIEM: &str = "/Lotus/Types/Game/Projections/T5VoidProjectionImmortalOmniA";

    #[test]
    fn one_era_named_by_its_relics() {
        assert_eq!(scan(&[1], &[MESO, MESO]), Some(RelicScreen::Era("VoidT2")));
        assert_eq!(scan(&[1], &[AXI]), Some(RelicScreen::Era("VoidT4")));
        assert_eq!(scan(&[1], &[REQUIEM]), Some(RelicScreen::Era("VoidT5")));
    }

    #[test]
    fn one_era_without_owned_relics() {
        assert_eq!(scan(&[1], &[]), None);
        assert_eq!(scan(&[1], &["/Lotus/Types/Items/MiscItems/Filler"]), None);
    }

    #[test]
    fn omnia_offers_every_era_but_requiem() {
        assert_eq!(
            scan(&[0, 1, 2, 3, 4], &[MESO, AXI]),
            Some(RelicScreen::AnyEra)
        );
        assert_eq!(scan(&[3, 0, 1, 4, 2], &[]), Some(RelicScreen::AnyEra));
    }

    #[test]
    fn orbiter_offers_requiem_too() {
        assert_eq!(
            scan(&[0, 1, 2, 3, 4, 5], &[MESO]),
            Some(RelicScreen::Orbiter)
        );
    }

    #[test]
    fn partial_or_unknown_lists() {
        assert_eq!(scan(&[], &[MESO]), None);
        assert_eq!(scan(&[0], &[MESO]), None);
        assert_eq!(scan(&[0, 1], &[MESO]), None);
        assert_eq!(scan(&[0, 1, 2, 3, 4, 5, 6], &[MESO]), None);
    }

    #[test]
    fn void_traces_last_number_upvalue() {
        let of = |numbers: &[f32]| {
            let reader = Heap::with_scripts(|heap| {
                let categories = heap.list(&[]);
                let fields = [
                    heap.table_field(CATEGORIES, categories),
                    heap.numbers_function_field(SELECTED_CALLBACK, numbers),
                ];
                let grid = heap.table(&fields);
                let confirm = heap.function_field(MANAGER_SCRIPT, &[grid]);
                vec![heap.table(&[confirm])]
            });
            traces(&reader)
        };
        assert_eq!(of(&[8123.25, 2.0, 430.0]), Some(430));
        assert_eq!(of(&[]), None);
        assert_eq!(traces(&game(&[1], &[MESO])), None);
    }

    #[test]
    fn no_relic_screen() {
        let reader = Heap::with_scripts(|heap| vec![heap.table(&[])]);
        assert_eq!(offered(&reader), None);
    }
}
