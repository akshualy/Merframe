use crate::lua::LuaTable;
use crate::lua::record::{FieldResult, LuaRecord};
use crate::shape::{CLIP, GRID_ELEMENTS, GameScreen, GameScreenId, ScreenScript};

const OFFER_GRID: &str = "ItemGrid.GridItem";
const OFFER_ID: &str = "VendorItemId";
const DESCRIPTION: &str = "Description";

pub static VENDOR_SHOP: GameScreen<Vec<VendorShopOffer>> = GameScreen {
    id: GameScreenId::VendorShop,
    function: "SetBuyItemFunction",
    decode: vendor_shop,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VendorShopOffer {
    pub offer_id: String,
    pub description: String,
}

impl VendorShopOffer {
    fn from_record(row: &LuaRecord<'_>) -> FieldResult<Self> {
        Ok(Self {
            offer_id: row.get(OFFER_ID)?,
            description: row.get(DESCRIPTION)?,
        })
    }
}

fn vendor_shop(script: &mut ScreenScript<'_>) -> FieldResult<Option<Vec<VendorShopOffer>>> {
    let grid = script
        .records()
        .filter(|local| local.get::<String>(CLIP).as_deref() == Ok(OFFER_GRID))
        .find_map(|local| local.get::<LuaTable>(GRID_ELEMENTS).ok())
        .ok_or(GRID_ELEMENTS)?;
    let rows: Vec<_> = grid.records(script.reader).collect();
    if rows.is_empty() {
        script.pending();
        return Ok(None);
    }

    rows.iter()
        .filter(|row| row.field(OFFER_ID).is_some())
        .map(VendorShopOffer::from_record)
        .collect::<FieldResult<_>>()
        .map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lua::tests::{Field, Heap};
    use crate::shape::NAME;
    use crate::{ScreenReader, ScreenScriptShape};

    const KUVA: (&str, &str) = ("6b0000000000000000000001", "/Lotus/Language/Items/KuvaDesc");
    const RIVEN: (&str, &str) = ("6b0000000000000000000002", "");

    fn shop(offers: &[(&str, &str)]) -> ScreenReader {
        screen(offers, |heap, (offer_id, description)| {
            vec![
                heap.text_field(OFFER_ID, offer_id),
                heap.text_field(DESCRIPTION, description),
            ]
        })
    }

    fn screen<T: Copy>(rows: &[T], fields: impl Fn(&mut Heap, T) -> Vec<Field>) -> ScreenReader {
        Heap::with_scripts(|heap| {
            let rows: Vec<u64> = rows
                .iter()
                .map(|&row| {
                    let mut fields = fields(heap, row);
                    fields.push(heap.text_field(CLIP, OFFER_GRID));
                    heap.table(&fields)
                })
                .collect();
            let elements = heap.list(&rows);
            let fields = [
                heap.text_field(CLIP, OFFER_GRID),
                heap.table_field(GRID_ELEMENTS, elements),
            ];
            let grid = heap.table(&fields);

            let mut locals: Vec<u64> = rows.first().copied().into_iter().collect();
            locals.push(grid);
            let script = [heap.function_field(VENDOR_SHOP.function, &locals)];
            vec![heap.table(&script)]
        })
        .screens()
    }

    #[test]
    fn offers_with_a_focused_row() {
        let expected = [KUVA, RIVEN].map(|(offer_id, description)| VendorShopOffer {
            offer_id: offer_id.to_owned(),
            description: description.to_owned(),
        });

        assert_eq!(
            shop(&[KUVA, RIVEN]).read(&VENDOR_SHOP),
            Some(expected.to_vec())
        );
    }

    #[test]
    fn syndicate_rows_have_no_offers() {
        let syndicate = screen(&["Sigil"], |heap, name| vec![heap.text_field(NAME, name)]);

        assert_eq!(
            syndicate.sample(&VENDOR_SHOP),
            (Some(vec![]), ScreenScriptShape::Intact)
        );
    }

    #[test]
    fn empty_grid_is_pending() {
        assert_eq!(
            shop(&[]).sample(&VENDOR_SHOP),
            (None, ScreenScriptShape::Pending)
        );
    }
}
