use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use wf_mem::{MemoryReader, Region, read_u32_le, read_u64_le};

use crate::roots::{POINTER, heap_regions, image_data, in_heap, words};
use crate::{Result, ScanError};

const STRING_TAG: u8 = 6;
const STRING_HEADER: usize = 24;
const INLINE_TEXT: usize = 40;
const STRING_PREFETCH: usize = STRING_HEADER + INLINE_TEXT;
const BOOLEAN_TAG: u32 = 1;
const NUMBER_TAG: u32 = 3;
const TABLE_TAG: u32 = 7;
const FUNCTION_TAG: u32 = 8;
const USERDATA_TAG: u32 = 9;
const THREAD_TAG: u8 = 10;
const BUFFER_TAG: u32 = 11;
const KEY_TAG_MASK: u32 = 0xF;
const USERDATA_LEN: usize = 4;
const USERDATA_HEADER: usize = 0x10;
const MAX_USERDATA: usize = 1 << 12;

const TABLE_HEADER: usize = 0x30;
const TABLE_NODE_BITS: usize = 6;
const TABLE_ARRAY_SIZE: usize = 8;
const TABLE_ARRAY: usize = 0x18;
const TABLE_NODES: usize = 0x20;
const NODE: usize = 32;
const NODE_KEY: usize = 16;
const SLOT_TAG: usize = 12;
const MAX_NODE_BITS: u8 = 20;
const MAX_ARRAY: u32 = 1 << 20;
const MAX_STRING: usize = 1 << 16;

const CLOSURE_HEADER: usize = 8;
const CLOSURE_SLOTS: u64 = 0x20;
const CLOSURE_NATIVE: usize = 3;
const CLOSURE_UPVALUES: usize = 4;
const UPVALUE_SLOT: usize = 8;
const CLOSED_SLOT: usize = 0x10;

const THREAD_FIELDS: usize = 0x100;
const GLOBAL_STATE_FIELDS: usize = 0x1000;
const ATOM_KEY_TAG: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LuaTable(u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LuaFunction(u64);

#[derive(Debug, Clone, PartialEq)]
pub enum LuaValue {
    Boolean(bool),
    Text(String),
    Number(f32),
    Table(LuaTable),
    Function(LuaFunction),
    Userdata(u64),
    Other,
}

impl LuaValue {
    pub fn boolean(self) -> Option<bool> {
        match self {
            Self::Boolean(flag) => Some(flag),
            _ => None,
        }
    }

    pub fn text(self) -> Option<String> {
        match self {
            Self::Text(text) => Some(text),
            _ => None,
        }
    }

    pub fn number(self) -> Option<f32> {
        match self {
            Self::Number(number) => Some(number),
            _ => None,
        }
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn whole(self) -> Option<u32> {
        let number = self.number()?;
        (number >= 0.0 && number.fract() == 0.0).then_some(number as u32)
    }

    pub fn table(self) -> Option<LuaTable> {
        match self {
            Self::Table(table) => Some(table),
            _ => None,
        }
    }

    pub fn function(self) -> Option<LuaFunction> {
        match self {
            Self::Function(function) => Some(function),
            _ => None,
        }
    }

    pub fn userdata(self) -> Option<u64> {
        match self {
            Self::Userdata(object) => Some(object),
            _ => None,
        }
    }
}

fn slot_tag(slot: &[u8]) -> Option<u32> {
    read_u32_le(slot, SLOT_TAG)
}

fn string_bytes<'a>(
    reader: &dyn MemoryReader,
    object: u64,
    head: &'a mut [u8; STRING_PREFETCH],
    expected_len: Option<usize>,
) -> Option<Cow<'a, [u8]>> {
    let read = reader
        .read(object, head)
        .ok()
        .filter(|read| *read >= STRING_HEADER)?;
    let head = &head[..read];
    if head[0] != STRING_TAG {
        return None;
    }

    let len = usize::try_from(read_u32_le(head, STRING_HEADER - 4)?).ok()?;
    if len > MAX_STRING || expected_len.is_some_and(|expected| expected != len) {
        return None;
    }

    match head.get(STRING_HEADER..STRING_HEADER + len) {
        Some(text) => Some(Cow::Borrowed(text)),
        None => reader
            .read_vec(object + STRING_HEADER as u64, len)
            .ok()
            .map(Cow::Owned),
    }
}

fn read_text(reader: &dyn MemoryReader, object: u64) -> Option<String> {
    let mut head = [0u8; STRING_PREFETCH];
    let text = string_bytes(reader, object, &mut head, None)?;
    String::from_utf8(text.into_owned()).ok()
}

pub(crate) fn read_userdata(reader: &dyn MemoryReader, object: u64) -> Option<Vec<u8>> {
    let mut header = [0u8; USERDATA_HEADER];
    reader.read_exact(object, &mut header).ok()?;
    if u32::from(header[0]) != USERDATA_TAG {
        return None;
    }

    let len = usize::try_from(read_u32_le(&header, USERDATA_LEN)?).ok()?;
    if len > MAX_USERDATA {
        return None;
    }

    reader.read_vec(object + USERDATA_HEADER as u64, len).ok()
}

fn value(reader: &dyn MemoryReader, slot: &[u8]) -> Option<LuaValue> {
    let payload = read_u64_le(slot, 0)?;
    Some(match slot_tag(slot)? {
        0 => return None,
        BOOLEAN_TAG => match read_u32_le(slot, 0)? {
            0 => LuaValue::Boolean(false),
            1 => LuaValue::Boolean(true),
            _ => LuaValue::Other,
        },
        tag if tag == u32::from(STRING_TAG) => LuaValue::Text(read_text(reader, payload)?),
        NUMBER_TAG => LuaValue::Number(f32::from_le_bytes(slot[..4].try_into().ok()?)),
        TABLE_TAG => LuaValue::Table(LuaTable(payload)),
        FUNCTION_TAG => LuaValue::Function(LuaFunction(payload)),
        USERDATA_TAG => LuaValue::Userdata(payload),
        _ => LuaValue::Other,
    })
}

fn values(slots: &[u8], decode: impl Fn(&[u8]) -> Option<LuaValue>) -> Vec<LuaValue> {
    slots
        .as_chunks::<NODE_KEY>()
        .0
        .iter()
        .filter_map(|slot| decode(slot))
        .collect()
}

fn table_slot(slot: &[u8]) -> Option<LuaTable> {
    if slot_tag(slot)? != TABLE_TAG {
        return None;
    }

    read_u64_le(slot, 0).map(LuaTable)
}

fn key_tag(key: &[u8]) -> Option<u32> {
    slot_tag(key).map(|tag| tag & KEY_TAG_MASK)
}

fn key_is(reader: &dyn MemoryReader, key: &[u8], name: &str) -> bool {
    let mut head = [0u8; STRING_PREFETCH];
    key_tag(key) == Some(u32::from(STRING_TAG))
        && read_u64_le(key, 0)
            .and_then(|object| string_bytes(reader, object, &mut head, Some(name.len())))
            .is_some_and(|text| text == name.as_bytes())
}

impl LuaTable {
    fn header(self, reader: &dyn MemoryReader) -> Option<[u8; TABLE_HEADER]> {
        let mut header = [0u8; TABLE_HEADER];
        reader.read_exact(self.0, &mut header).ok()?;
        (u32::from(header[0]) == TABLE_TAG).then_some(header)
    }

    fn nodes(self, reader: &dyn MemoryReader) -> Option<Vec<u8>> {
        let header = self.header(reader)?;
        let bits = header[TABLE_NODE_BITS];
        if bits > MAX_NODE_BITS {
            return None;
        }
        reader
            .read_vec(read_u64_le(&header, TABLE_NODES)?, NODE << bits)
            .ok()
    }

    fn find(self, reader: &dyn MemoryReader, is_key: impl Fn(&[u8]) -> bool) -> Option<LuaValue> {
        let nodes = self.nodes(reader)?;
        let node = nodes
            .as_chunks::<NODE>()
            .0
            .iter()
            .find(|node| is_key(&node[NODE_KEY..]))?;
        value(reader, &node[..NODE_KEY])
    }

    pub fn field(self, reader: &dyn MemoryReader, name: &str) -> Option<LuaValue> {
        self.find(reader, |key| key_is(reader, key, name))
    }

    pub fn text(self, reader: &dyn MemoryReader, name: &str) -> Option<String> {
        self.field(reader, name)?.text()
    }

    pub fn filled_text(self, reader: &dyn MemoryReader, name: &str) -> Option<String> {
        self.text(reader, name).filter(|text| !text.is_empty())
    }

    pub(crate) fn userdata_contents(
        self,
        reader: &dyn MemoryReader,
        name: &str,
    ) -> Option<Vec<u8>> {
        read_userdata(reader, self.field(reader, name)?.userdata()?)
    }

    fn nodes_holding(self, reader: &dyn MemoryReader, tag: u32) -> Vec<[u8; NODE]> {
        self.nodes(reader)
            .unwrap_or_default()
            .as_chunks::<NODE>()
            .0
            .iter()
            .filter(|node| slot_tag(&node[..NODE_KEY]) == Some(tag))
            .copied()
            .collect()
    }

    fn functions(self, reader: &dyn MemoryReader) -> impl Iterator<Item = LuaFunction> {
        self.nodes_holding(reader, FUNCTION_TAG)
            .into_iter()
            .filter_map(|node| read_u64_le(&node, 0).map(LuaFunction))
    }

    pub fn items(self, reader: &dyn MemoryReader) -> Vec<LuaValue> {
        let Some(header) = self.header(reader) else {
            return Vec::new();
        };
        let slots = read_u32_le(&header, TABLE_ARRAY_SIZE)
            .filter(|size| *size <= MAX_ARRAY)
            .and_then(|size| usize::try_from(size).ok())
            .zip(read_u64_le(&header, TABLE_ARRAY))
            .and_then(|(size, array)| reader.read_vec(array, size * NODE_KEY).ok())
            .unwrap_or_default();
        values(&slots, |slot| value(reader, slot))
    }

    pub fn tables(self, reader: &dyn MemoryReader) -> Vec<LuaTable> {
        self.items(reader)
            .into_iter()
            .filter_map(LuaValue::table)
            .collect()
    }
}

enum LuaUpvalue {
    Closed([u8; NODE_KEY]),
    Open(u64),
}

impl LuaUpvalue {
    fn read(reader: &dyn MemoryReader, slot: &[u8]) -> Option<Self> {
        let object = read_u64_le(slot, 0)?;
        let mut cell = [0; CLOSED_SLOT + NODE_KEY];
        reader.read_exact(object, &mut cell).ok()?;

        if u32::from(cell[0]) != slot_tag(slot)? {
            return None;
        }

        let address = read_u64_le(&cell, UPVALUE_SLOT)?;
        if address == object + CLOSED_SLOT as u64 {
            Some(Self::Closed(cell[CLOSED_SLOT..].try_into().ok()?))
        } else {
            Some(Self::Open(address))
        }
    }

    fn value(self, reader: &dyn MemoryReader) -> Option<LuaValue> {
        match self {
            Self::Closed(slot) => value(reader, &slot),
            Self::Open(address) => {
                let mut slot = [0; NODE_KEY];
                reader.read_exact(address, &mut slot).ok()?;
                value(reader, &slot)
            }
        }
    }
}

fn is_thread(reader: &dyn MemoryReader, address: u64) -> bool {
    let mut tag = [0u8; 1];
    reader.read_exact(address, &mut tag).is_ok() && tag[0] == THREAD_TAG
}

impl LuaFunction {
    fn slots(self, reader: &dyn MemoryReader) -> Vec<u8> {
        let mut header = [0u8; CLOSURE_HEADER];
        if reader.read_exact(self.0, &mut header).is_err()
            || u32::from(header[0]) != FUNCTION_TAG
            || header[CLOSURE_NATIVE] != 0
        {
            return Vec::new();
        }

        reader
            .read_vec(
                self.0 + CLOSURE_SLOTS,
                usize::from(header[CLOSURE_UPVALUES]) * NODE_KEY,
            )
            .unwrap_or_default()
    }

    fn closed_upvalue_tag(self, reader: &dyn MemoryReader) -> Option<u32> {
        self.slots(reader)
            .as_chunks::<NODE_KEY>()
            .0
            .iter()
            .filter(|slot| slot_tag(*slot).is_some_and(|tag| tag > BUFFER_TAG))
            .find(|slot| matches!(LuaUpvalue::read(reader, *slot), Some(LuaUpvalue::Closed(_))))
            .and_then(|slot| slot_tag(slot))
    }
}

#[derive(Debug)]
pub struct LuaState {
    thread: u64,
    globals_field: u64,
    globals: LuaTable,
    registry: LuaTable,
    upvalue_tag: OnceLock<u32>,
    owners: Mutex<BTreeMap<String, LuaTable>>,
}

impl LuaState {
    pub fn locate(reader: &dyn MemoryReader) -> Result<Self> {
        let regions = reader.regions()?;
        let heap = heap_regions(&regions);
        let image = image_data(reader, &regions)?;

        let mut threads = image
            .iter()
            .flat_map(|region| words(&region.data))
            .map(|(_, address)| address)
            .filter(|address| in_heap(&heap, *address) && is_thread(reader, *address))
            .peekable();
        threads.peek().ok_or(ScanError::LuaLayout("Lua thread"))?;

        let mut states = threads
            .flat_map(|thread| Self::candidates(reader, &heap, thread))
            .peekable();
        states
            .peek()
            .ok_or(ScanError::LuaLayout("Lua globals and registry"))?;

        states
            .find(|state| state.has_scripts(reader))
            .ok_or(ScanError::LuaLayout("Lua registry script tables"))
    }

    fn candidates(reader: &dyn MemoryReader, heap: &[&Region], thread: u64) -> Vec<Self> {
        let fields = reader.read_vec(thread, THREAD_FIELDS).unwrap_or_default();
        let pointers: Vec<(usize, u64)> = words(&fields)
            .filter(|(_, pointer)| in_heap(heap, *pointer))
            .collect();
        let global_states: Vec<Vec<u8>> = pointers
            .iter()
            .filter_map(|(_, state)| reader.read_vec(*state, GLOBAL_STATE_FIELDS).ok())
            .collect();

        let mut candidates = Vec::new();
        for (globals_field, table) in pointers {
            let globals = LuaTable(table);
            if globals.header(reader).is_none() {
                continue;
            }

            let registries = global_states
                .iter()
                .flat_map(|state| Self::registries(state, globals));
            candidates.extend(registries.map(|registry| Self {
                thread,
                globals_field: globals_field as u64,
                globals,
                registry,
                upvalue_tag: OnceLock::new(),
                owners: Mutex::default(),
            }));
        }

        candidates
    }

    fn registries(fields: &[u8], globals: LuaTable) -> impl Iterator<Item = LuaTable> {
        let table = |offset: usize| table_slot(fields.get(offset..offset + NODE_KEY)?);
        (0..fields.len())
            .step_by(POINTER)
            .filter(move |offset| table(*offset) == Some(globals))
            .filter_map(move |offset| table(offset + NODE_KEY))
    }

    fn has_scripts(&self, reader: &dyn MemoryReader) -> bool {
        self.scripts(reader)
            .into_iter()
            .any(|script| script.nodes(reader).is_some())
    }

    pub fn locals(&self, reader: &dyn MemoryReader, script: LuaTable) -> Vec<LuaTable> {
        let mut tables: Vec<LuaTable> = script
            .functions(reader)
            .flat_map(|function| self.upvalues(reader, function))
            .filter_map(LuaValue::table)
            .collect();
        tables.sort_unstable_by_key(|table| table.0);
        tables.dedup();
        tables
    }

    pub fn upvalues(&self, reader: &dyn MemoryReader, function: LuaFunction) -> Vec<LuaValue> {
        let tag = self.upvalue_tag(reader);
        values(&function.slots(reader), |slot| {
            if slot_tag(slot) == tag {
                LuaUpvalue::read(reader, slot)?.value(reader)
            } else {
                value(reader, slot)
            }
        })
    }

    fn upvalue_tag(&self, reader: &dyn MemoryReader) -> Option<u32> {
        if let Some(tag) = self.upvalue_tag.get() {
            return Some(*tag);
        }

        let tag = self
            .scripts(reader)
            .into_iter()
            .flat_map(|script| script.functions(reader))
            .find_map(|function| function.closed_upvalue_tag(reader))?;
        Some(*self.upvalue_tag.get_or_init(|| tag))
    }

    pub fn holds(&self, reader: &dyn MemoryReader) -> bool {
        is_thread(reader, self.thread)
            && reader.read_u64(self.thread + self.globals_field).ok() == Some(self.globals.0)
    }

    fn cache(&self) -> MutexGuard<'_, BTreeMap<String, LuaTable>> {
        self.owners.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn owner<T>(
        &self,
        reader: &dyn MemoryReader,
        tables: Vec<LuaTable>,
        name: &str,
        select: impl Fn(LuaTable, LuaValue) -> Option<T>,
    ) -> Option<T> {
        let cached = self
            .cache()
            .get(name)
            .copied()
            .filter(|table| tables.contains(table));
        let (owner, selected) = cached.into_iter().chain(tables).find_map(|table| {
            let field = table.field(reader, name)?;
            Some((table, select(table, field)?))
        })?;

        if cached != Some(owner) {
            self.cache().insert(name.to_owned(), owner);
        }

        Some(selected)
    }

    pub fn shared(&self, reader: &dyn MemoryReader, name: &str) -> Option<LuaValue> {
        let tables = self
            .globals
            .nodes_holding(reader, TABLE_TAG)
            .iter()
            .filter(|node| key_tag(&node[NODE_KEY..]) == Some(ATOM_KEY_TAG))
            .filter_map(|node| read_u64_le(node, 0).map(LuaTable))
            .collect();
        self.owner(reader, tables, name, |_, value| Some(value))
    }

    pub fn global(&self, reader: &dyn MemoryReader, name: &str) -> Option<LuaValue> {
        self.globals.field(reader, name)
    }

    pub fn script_with(&self, reader: &dyn MemoryReader, name: &str) -> Option<LuaTable> {
        self.owner(reader, self.scripts(reader), name, |script, _| Some(script))
    }

    pub(crate) fn locals_sharing(
        &self,
        reader: &dyn MemoryReader,
        name: &str,
        shared: LuaTable,
    ) -> Option<Vec<LuaTable>> {
        self.owner(reader, self.scripts(reader), name, |script, _| {
            Some(self.locals(reader, script)).filter(|locals| locals.contains(&shared))
        })
    }

    pub fn scripts(&self, reader: &dyn MemoryReader) -> Vec<LuaTable> {
        self.registry.tables(reader)
    }
}

#[cfg(test)]
pub(crate) mod tests;
