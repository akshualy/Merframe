use std::cell::OnceCell;

use wf_mem::MemoryReader;

use super::{
    LuaFunction, LuaTable, LuaValue, NODE, NODE_KEY, read_text, read_userdata, slot_tag,
    string_key, value,
};

pub(crate) type FieldResult<T> = Result<T, &'static str>;

pub(crate) struct LuaRecord<'a> {
    reader: &'a dyn MemoryReader,
    fields: Vec<LuaEntry>,
}

struct LuaEntry {
    key: u64,
    name: OnceCell<Option<String>>,
    slot: [u8; NODE_KEY],
}

impl LuaTable {
    pub(crate) fn records(self, reader: &dyn MemoryReader) -> impl Iterator<Item = LuaRecord<'_>> {
        self.tables(reader)
            .into_iter()
            .map(move |row| row.record(reader))
    }

    pub(crate) fn record(self, reader: &dyn MemoryReader) -> LuaRecord<'_> {
        let nodes = self.nodes(reader).unwrap_or_default();
        let fields = nodes
            .as_chunks::<NODE>()
            .0
            .iter()
            .filter_map(|node| {
                let (slot, key) = node.split_first_chunk::<NODE_KEY>()?;
                if slot_tag(slot)? == 0 {
                    return None;
                }

                Some(LuaEntry {
                    key: string_key(key)?,
                    name: OnceCell::new(),
                    slot: *slot,
                })
            })
            .collect();

        LuaRecord { reader, fields }
    }
}

pub(crate) trait LuaField: Sized {
    fn decode(value: LuaValue) -> Option<Self>;
}

macro_rules! lua_fields {
    ($($ty:ty => $decode:ident),+ $(,)?) => {
        $(impl LuaField for $ty {
            fn decode(value: LuaValue) -> Option<Self> {
                value.$decode()
            }
        })+
    };
}

lua_fields! {
    String => text,
    u32 => whole,
    bool => boolean,
    LuaTable => table,
    LuaFunction => function,
    u64 => userdata,
}

impl LuaField for usize {
    fn decode(value: LuaValue) -> Option<Self> {
        Self::try_from(value.whole()?).ok()
    }
}

impl<'a> LuaRecord<'a> {
    pub(crate) fn field(&self, name: &str) -> Option<LuaValue> {
        let entry = self.fields.iter().find(|field| {
            field
                .name
                .get_or_init(|| read_text(self.reader, field.key))
                .as_deref()
                == Some(name)
        })?;
        Some(value(self.reader, &entry.slot).unwrap_or(LuaValue::Other))
    }

    pub(crate) fn get<T: LuaField>(&self, name: &'static str) -> FieldResult<T> {
        self.field(name).and_then(T::decode).ok_or(name)
    }

    pub(crate) fn optional<T: LuaField>(&self, name: &'static str) -> FieldResult<Option<T>> {
        self.field(name)
            .map(|value| T::decode(value).ok_or(name))
            .transpose()
    }

    pub(crate) fn userdata(&self, name: &'static str) -> FieldResult<Vec<u8>> {
        read_userdata(self.reader, self.get(name)?).ok_or(name)
    }

    pub(crate) fn nested(&self, name: &'static str) -> FieldResult<LuaRecord<'a>> {
        Ok(self.get::<LuaTable>(name)?.record(self.reader))
    }
}
