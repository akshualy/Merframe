use crate::lua::LuaTable;
use crate::lua::record::{FieldResult, LuaRecord};
use crate::shape::{
    CLIP, COUNT, ELEMENTS, FULL_NAME, GRID_ELEMENTS, GameScreen, GameScreenId, NAME, ScreenScript,
};

const PRICE: &str = "SellingPrice";

pub static DUCAT_KIOSK: GameScreen<DucatKiosk> = GameScreen {
    id: GameScreenId::DucatKiosk,
    function: "SetOnMarkedToSellFunction",
    decode: kiosk,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KioskItem {
    pub item_type: String,
    pub name: String,
    pub count: u32,
    pub ducats: u32,
}

impl KioskItem {
    fn from_record(row: &LuaRecord<'_>) -> FieldResult<Self> {
        Ok(Self {
            item_type: row.get(FULL_NAME)?,
            name: row.get(NAME)?,
            count: row.get(COUNT)?,
            ducats: row.get(PRICE)?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DucatKiosk {
    pub owned: Vec<KioskItem>,
    pub marked: Vec<KioskItem>,
}

fn kiosk(script: &mut ScreenScript<'_>) -> FieldResult<Option<DucatKiosk>> {
    let mut owned = Err(CLIP);
    let mut marked = Err(CLIP);

    for local in script.records() {
        match local.get::<String>(CLIP).as_deref() {
            Ok("InventoryGrid.InventoryItem") if owned.is_err() => owned = local.get(GRID_ELEMENTS),
            Ok("SellList.List.Item") if marked.is_err() => marked = local.get(ELEMENTS),
            _ => {}
        }

        if owned.is_ok() && marked.is_ok() {
            break;
        }
    }

    let owned = items(script, owned?)?;
    let marked = items(script, marked?)?;
    if owned.is_empty() {
        script.pending();
        return Ok(None);
    }

    Ok(Some(DucatKiosk { owned, marked }))
}

fn items(script: &ScreenScript<'_>, list: LuaTable) -> FieldResult<Vec<KioskItem>> {
    let mut items = Vec::new();
    for row in list.records(script.reader) {
        match KioskItem::from_record(&row) {
            Ok(item) => items.push(item),
            Err(FULL_NAME) if row.field(NAME).is_none() => {}
            Err(name) => return Err(name),
        }
    }

    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lua::tests::Heap;
    use crate::{ScreenReader, ScreenScriptShape};

    const STOCK: Entry<'_> = (
        "/Lotus/Types/Recipes/Weapons/WeaponParts/BratonPrimeStock",
        "Braton Prime Stock",
        7,
        Some(15),
    );
    const LINK: Entry<'_> = (
        "/Lotus/Types/Recipes/Weapons/WeaponParts/AkboltoPrimeLink",
        "Akbolto Prime Link",
        2,
        Some(45),
    );

    type Entry<'a> = (&'a str, &'a str, u16, Option<u16>);

    fn list(heap: &mut Heap, clip: &str, elements: &str, entries: &[Entry<'_>]) -> [u64; 2] {
        let mut tables: Vec<u64> = entries
            .iter()
            .map(|(item_type, name, count, ducats)| {
                let mut fields = vec![
                    heap.text_field(CLIP, clip),
                    heap.text_field(FULL_NAME, item_type),
                    heap.text_field(NAME, name),
                    heap.number_field(COUNT, f32::from(*count)),
                ];
                fields.extend(ducats.map(|ducats| heap.number_field(PRICE, f32::from(ducats))));
                heap.table(&fields)
            })
            .collect();
        tables.push(heap.table(&[]));

        let array = heap.list(&tables);
        let fields = [
            heap.text_field(CLIP, clip),
            heap.table_field(elements, array),
        ];
        [tables[0], heap.table(&fields)]
    }

    fn kiosk(owned: &[Entry<'_>], marked: &[Entry<'_>]) -> ScreenReader {
        Heap::with_scripts(|heap| {
            let [_, grid] = list(heap, "InventoryGrid.InventoryItem", GRID_ELEMENTS, owned);
            let [focused, sell_list] = list(heap, "SellList.List.Item", ELEMENTS, marked);
            let script = [heap.function_field(DUCAT_KIOSK.function, &[focused, grid, sell_list])];
            vec![heap.table(&script)]
        })
        .screens()
    }

    fn expected((item_type, name, count, ducats): Entry<'_>) -> KioskItem {
        KioskItem {
            item_type: item_type.to_owned(),
            name: name.to_owned(),
            count: u32::from(count),
            ducats: u32::from(ducats.unwrap()),
        }
    }

    #[test]
    fn marked_items() {
        let marked = (STOCK.0, STOCK.1, 3, STOCK.3);
        assert_eq!(
            kiosk(&[STOCK, LINK], &[marked]).read(&DUCAT_KIOSK),
            Some(DucatKiosk {
                owned: vec![expected(STOCK), expected(LINK)],
                marked: vec![expected(marked)],
            })
        );
    }

    #[test]
    fn only_an_empty_grid_is_pending() {
        assert_eq!(
            kiosk(&[], &[]).sample(&DUCAT_KIOSK),
            (None, ScreenScriptShape::Pending)
        );
        assert_eq!(
            kiosk(&[LINK], &[]).shape(&DUCAT_KIOSK),
            ScreenScriptShape::Intact
        );
    }

    #[test]
    fn one_unpriced_item_fails_the_read() {
        let unpriced = (LINK.0, LINK.1, LINK.2, None);
        assert_eq!(
            kiosk(&[STOCK, unpriced], &[]).sample(&DUCAT_KIOSK),
            (None, ScreenScriptShape::Changed(PRICE))
        );
    }
}
