use super::*;
use crate::fake::FakeReader;

pub(crate) const IMAGE: u64 = 0x10_0000;
pub(crate) const HEAP: u64 = 0x1000;
const THREAD: usize = 0x100;
const GLOBAL_STATE: usize = 0x200;
const GLOBALS: usize = 0x300;
const REGISTRY: usize = 0x400;
const SHARED: usize = 0x500;
const SHARED_ATOM: u64 = 0x51;
pub(crate) const FREE: usize = 0x600;

pub(crate) type Field = (u64, u32, u64, u32);

pub(crate) struct Heap {
    pub(crate) bytes: Vec<u8>,
    pub(crate) shared: Vec<Field>,
    globals: Vec<Field>,
    next: usize,
}

fn address(offset: usize) -> u64 {
    HEAP + u64::try_from(offset).unwrap()
}

impl LuaTable {
    pub(crate) fn at(address: u64) -> Self {
        Self(address)
    }
}

impl Heap {
    fn put(&mut self, offset: usize, bytes: &[u8]) {
        self.bytes[offset..offset + bytes.len()].copy_from_slice(bytes);
    }

    fn put_u64(&mut self, offset: usize, word: u64) {
        self.put(offset, &word.to_le_bytes());
    }

    fn put_slot(&mut self, offset: usize, payload: u64, tag: u32) {
        self.put_u64(offset, payload);
        self.put(offset + SLOT_TAG, &tag.to_le_bytes());
    }

    fn take(&mut self, len: usize) -> usize {
        let at = self.next;
        self.next += len.next_multiple_of(16);
        at
    }

    pub(crate) fn text(&mut self, text: &str) -> u64 {
        let at = self.take(STRING_HEADER + text.len());
        self.bytes[at] = STRING_TAG;
        let len = u32::try_from(text.len()).unwrap();
        self.put(at + STRING_HEADER - 4, &len.to_le_bytes());
        self.put(at + STRING_HEADER, text.as_bytes());
        address(at)
    }

    fn table_at(&mut self, at: usize, fields: &[Field], items: &[(u64, u32)]) {
        let bits = fields.len().next_power_of_two().trailing_zeros();
        let nodes = self.take(NODE << bits);
        let array = self.take(16 * items.len().max(1));
        self.bytes[at] = u8::try_from(TABLE_TAG).unwrap();
        self.bytes[at + TABLE_NODE_BITS] = u8::try_from(bits).unwrap();
        let size = u32::try_from(items.len()).unwrap();
        self.put(at + TABLE_ARRAY_SIZE, &size.to_le_bytes());
        self.put_u64(at + TABLE_ARRAY, address(array));
        self.put_u64(at + TABLE_NODES, address(nodes));
        for (index, (key, key_tag, payload, tag)) in fields.iter().enumerate() {
            self.put_slot(nodes + index * NODE, *payload, *tag);
            self.put_slot(nodes + index * NODE + NODE_KEY, *key, *key_tag);
        }
        for (index, (payload, tag)) in items.iter().enumerate() {
            self.put_slot(array + index * 16, *payload, *tag);
        }
    }

    pub(crate) fn table(&mut self, fields: &[Field]) -> u64 {
        let at = self.take(TABLE_HEADER);
        self.table_at(at, fields, &[]);
        address(at)
    }

    fn array(&mut self, items: &[(u64, u32)]) -> u64 {
        let at = self.take(TABLE_HEADER);
        self.table_at(at, &[], items);
        address(at)
    }

    pub(crate) fn list(&mut self, items: &[u64]) -> u64 {
        let items: Vec<(u64, u32)> = items.iter().map(|item| (*item, TABLE_TAG)).collect();
        self.array(&items)
    }

    pub(crate) fn number_list(&mut self, numbers: &[f32]) -> u64 {
        let items: Vec<(u64, u32)> = numbers
            .iter()
            .map(|number| (u64::from(number.to_bits()), NUMBER_TAG))
            .collect();
        self.array(&items)
    }

    pub(crate) fn grid(&mut self, elements_key: &str, elements: &[u64]) -> u64 {
        let elements = self.list(elements);
        let grid = [self.table_field(elements_key, elements)];
        self.table(&grid)
    }

    pub(crate) fn function_field(&mut self, name: &str, upvalues: &[u64]) -> Field {
        let upvalues: Vec<(u64, u32)> = upvalues.iter().map(|table| (*table, TABLE_TAG)).collect();
        self.closure_field(name, &upvalues)
    }

    pub(crate) fn flag_function_field(&mut self, name: &str, flag: bool) -> Field {
        self.closure_field(name, &[(u64::from(flag), BOOLEAN_TAG)])
    }

    pub(crate) fn numbers_function_field(&mut self, name: &str, numbers: &[f32]) -> Field {
        let upvalues: Vec<(u64, u32)> = numbers
            .iter()
            .map(|number| (u64::from(number.to_bits()), NUMBER_TAG))
            .collect();
        self.closure_field(name, &upvalues)
    }

    fn closure_field(&mut self, name: &str, upvalues: &[(u64, u32)]) -> Field {
        let at = self.take(0x20 + upvalues.len() * NODE_KEY);
        self.bytes[at] = u8::try_from(FUNCTION_TAG).unwrap();
        self.bytes[at + CLOSURE_UPVALUES] = u8::try_from(upvalues.len()).unwrap();
        for (index, (payload, tag)) in upvalues.iter().enumerate() {
            let cell = self.take(0x20);
            self.put_u64(cell + 8, address(cell + 0x10));
            self.put_slot(cell + 0x10, *payload, *tag);
            self.put_slot(at + 0x20 + index * NODE_KEY, address(cell), UPVALUE_TAG);
        }
        (
            self.text(name),
            u32::from(STRING_TAG),
            address(at),
            FUNCTION_TAG,
        )
    }

    pub(crate) fn text_field(&mut self, name: &str, text: &str) -> Field {
        let tag = u32::from(STRING_TAG);
        (self.text(name), tag, self.text(text), tag)
    }

    pub(crate) fn flag_field(&mut self, name: &str, flag: bool) -> Field {
        (
            self.text(name),
            u32::from(STRING_TAG),
            u64::from(flag),
            BOOLEAN_TAG,
        )
    }

    pub(crate) fn table_field(&mut self, name: &str, table: u64) -> Field {
        (self.text(name), u32::from(STRING_TAG), table, TABLE_TAG)
    }

    pub(crate) fn number_field(&mut self, name: &str, number: f32) -> Field {
        (
            self.text(name),
            u32::from(STRING_TAG),
            u64::from(number.to_bits()),
            NUMBER_TAG,
        )
    }

    pub(crate) fn blob(&mut self, bytes: &[u8]) -> u64 {
        let at = self.take(bytes.len());
        self.put(at, bytes);
        address(at)
    }

    pub(crate) fn userdata(&mut self, data: &[u8]) -> u64 {
        self.blob(&userdata_object(data))
    }

    pub(crate) fn userdata_field(&mut self, name: &str, object: u64) -> Field {
        (self.text(name), u32::from(STRING_TAG), object, USERDATA_TAG)
    }

    pub(crate) fn global(&mut self, field: Field) {
        self.globals.push(field);
    }

    pub(crate) fn with_scripts(scripts: impl FnOnce(&mut Self) -> Vec<u64>) -> FakeReader {
        let mut heap = Self {
            bytes: vec![0u8; 0x4000],
            shared: Vec::new(),
            globals: Vec::new(),
            next: FREE,
        };
        let scripts: Vec<(u64, u32)> = scripts(&mut heap)
            .into_iter()
            .map(|script| (script, TABLE_TAG))
            .collect();
        heap.bytes[THREAD] = THREAD_TAG;
        heap.put_u64(THREAD + 0x10, address(SHARED));
        heap.put_u64(THREAD + 0x18, address(GLOBAL_STATE));
        heap.put_u64(THREAD + 0x58, address(GLOBALS));
        heap.put_slot(GLOBAL_STATE + 0x90, address(GLOBALS), TABLE_TAG);
        heap.put_slot(GLOBAL_STATE + 0xa0, address(REGISTRY), TABLE_TAG);
        let shared = (SHARED_ATOM, ATOM_KEY_TAG, address(SHARED), TABLE_TAG);
        let globals: Vec<Field> = [shared].into_iter().chain(heap.globals.drain(..)).collect();
        heap.table_at(GLOBALS, &globals, &[]);
        heap.table_at(REGISTRY, &[], &scripts);
        let shared = std::mem::take(&mut heap.shared);
        heap.table_at(SHARED, &shared, &[]);
        let mut image = vec![0u8; 0x100];
        image[0x40..0x48].copy_from_slice(&address(THREAD).to_le_bytes());
        FakeReader::with_image((IMAGE, image), vec![(HEAP, heap.bytes)])
    }
}

pub(crate) fn userdata_object(data: &[u8]) -> Vec<u8> {
    let mut object = vec![0u8; USERDATA_HEADER];
    object[0] = u8::try_from(USERDATA_TAG).unwrap();
    let len = u32::try_from(data.len()).unwrap();
    object[USERDATA_LEN..USERDATA_LEN + 4].copy_from_slice(&len.to_le_bytes());
    object.extend_from_slice(data);
    object
}

pub(crate) fn located(reader: &FakeReader) -> LuaState {
    LuaState::locate(reader).unwrap().unwrap()
}

pub(crate) type Read<T> = fn(&dyn MemoryReader, &LuaState, &mut Option<LuaTable>) -> T;

pub(crate) fn read_with<T>(reader: &FakeReader, read: Read<T>) -> T {
    read(reader, &located(reader), &mut None)
}

#[test]
fn state_through_image_pointer() {
    let reader = Heap::with_scripts(|heap| vec![heap.table(&[])]);
    assert!(located(&reader).holds(&reader));
}

#[test]
fn registry_scripts() {
    let reader = Heap::with_scripts(|heap| {
        let field = heap.text_field("mName", "Relay");
        vec![heap.table(&[field])]
    });
    let state = located(&reader);
    let scripts = state.scripts(&reader);
    assert_eq!(scripts.len(), 1);
    assert_eq!(
        scripts[0].field(&reader, "mName").and_then(LuaValue::text),
        Some("Relay".to_owned())
    );
}

#[test]
fn cached_script_revalidated() {
    let mut closed = 0;
    let reader = Heap::with_scripts(|heap| {
        let other = heap.text_field("mName", "Relay");
        let owner = heap.text_field("OnVoidRewards", "");
        let previous = heap.text_field("OnVoidRewards", "");
        closed = heap.table(&[previous]);
        vec![heap.table(&[other]), heap.table(&[owner])]
    });
    let state = located(&reader);
    let scripts = state.scripts(&reader);
    let (relay, rewards) = (scripts[0], scripts[1]);

    let mut cached = None;
    assert_eq!(
        state.cached_script(&reader, "OnVoidRewards", &mut cached),
        Some(rewards)
    );
    assert_eq!(cached, Some(rewards));

    let mut cached = Some(relay);
    assert_eq!(
        state.cached_script(&reader, "OnVoidRewards", &mut cached),
        Some(rewards)
    );

    let mut cached = Some(LuaTable::at(closed));
    assert_eq!(
        state.cached_script(&reader, "OnVoidRewards", &mut cached),
        Some(rewards)
    );
    assert_eq!(
        state.cached_script(&reader, "OnGiftRecipient", &mut cached),
        None
    );
    assert_eq!(cached, None);
}

fn string_object(text: &str) -> Vec<u8> {
    let mut object = vec![0u8; STRING_HEADER];
    object[0] = STRING_TAG;
    let len = u32::try_from(text.len()).unwrap();
    object[STRING_HEADER - 4..].copy_from_slice(&len.to_le_bytes());
    object.extend_from_slice(text.as_bytes());
    object
}

#[test]
fn text_at_region_end() {
    let reader = FakeReader::new(vec![(HEAP, string_object("Relay"))]);
    assert_eq!(read_text(&reader, HEAP), Some("Relay".to_owned()));
}

#[test]
fn text_past_the_head() {
    let text = "/Lotus/Types/Recipes/WarframeRecipes/VorunaPrimeHelmetBlueprint";
    let reader = FakeReader::new(vec![(HEAP, string_object(text))]);
    assert_eq!(read_text(&reader, HEAP), Some(text.to_owned()));
}

#[test]
fn key_compares_length_and_text() {
    let reader = FakeReader::new(vec![(HEAP, string_object("mElements"))]);
    let mut key = [0u8; NODE_KEY];
    key[..8].copy_from_slice(&HEAP.to_le_bytes());
    key[SLOT_TAG..].copy_from_slice(&u32::from(STRING_TAG).to_le_bytes());
    assert!(key_is(&reader, &key, "mElements"));
    assert!(!key_is(&reader, &key, "mElement"));
    assert!(!key_is(&reader, &key, "mElementz"));
}

#[test]
fn missing_image_pointer() {
    let reader = FakeReader::with_image((IMAGE, vec![0u8; 0x100]), vec![(HEAP, vec![0u8; 0x100])]);
    assert_eq!(LuaState::locate(&reader).unwrap(), None);
}
