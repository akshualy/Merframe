use wf_mem::{GAME_PROCESS, MemoryReader, Region};

use crate::{Result, ScanError};

pub const POINTER: usize = 8;

pub struct ImageRegion {
    pub start: u64,
    pub data: Vec<u8>,
}

pub fn image_data<R: MemoryReader + ?Sized>(
    reader: &R,
    regions: &[Region],
) -> Result<Vec<ImageRegion>> {
    let image = reader.module(GAME_PROCESS)?;
    let image = image.base..image.base + image.size;
    regions
        .iter()
        .filter(|region| region.readable && region.writable && image.contains(&region.range.start))
        .map(|region| {
            let start = region.range.start;
            let data = reader.read_vec(start, to_usize(region.size())?)?;
            Ok(ImageRegion { start, data })
        })
        .collect()
}

pub fn to_usize(value: u64) -> Result<usize> {
    usize::try_from(value).map_err(|_| ScanError::Length(value))
}

pub fn heap_regions(regions: &[Region]) -> Vec<&Region> {
    regions
        .iter()
        .filter(|region| region.is_anonymous_heap())
        .collect()
}

pub fn in_heap(heap: &[&Region], address: u64) -> bool {
    address.is_multiple_of(8) && heap.iter().any(|region| region.range.contains(&address))
}

pub fn words(bytes: &[u8]) -> impl Iterator<Item = (usize, u64)> {
    bytes
        .as_chunks::<POINTER>()
        .0
        .iter()
        .enumerate()
        .map(|(index, word)| (index * POINTER, u64::from_le_bytes(*word)))
}
