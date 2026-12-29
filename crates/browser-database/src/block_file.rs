//! A file in memory, in blocks, that knows what changed and can undo it.
//!
//! Changes sit in up to three layers, oldest first: the ones being stored now,
//! the ones a save asked for that wait their turn, and the ones since the last
//! save was asked for. A layer keeps the old content of each block it changed.
//! That is enough to undo it, and also to know what a block held at the end of
//! the layer below it, while SQLite writes on.

use std::collections::BTreeMap;

/// The size of a block: four of SQLite's pages. A small change touches a few
/// pages, so larger blocks would write mostly unchanged bytes. Smaller ones
/// would make many more records to read when the database is opened.
pub const BLOCK_SIZE: usize = 16 * 1024;

type Block = Box<[u8]>;

/// There is no memory left for the file.
#[derive(Debug, PartialEq, Eq)]
pub struct OutOfMemory;

/// One layer of changes.
#[derive(Default)]
struct Changes {
    /// The size of the file before these changes.
    old_size: u64,
    /// Each changed block as it was before, or `None` where there was none.
    old_blocks: BTreeMap<usize, Option<Block>>,
    /// The kept files next to the database are emptied with this layer.
    clears_kept_files: bool,
}

impl Changes {
    fn is_empty(&self) -> bool {
        self.old_blocks.is_empty() && !self.clears_kept_files
    }
}

/// What one write to the browser's storage holds.
#[derive(Debug, PartialEq, Eq)]
pub struct BlocksToStore<'a> {
    pub file_size: u64,
    /// Each changed block by its number, or `None` for one that is gone.
    pub blocks: Vec<(usize, Option<&'a [u8]>)>,
    pub clears_kept_files: bool,
}

/// The file.
#[derive(Default)]
pub struct BlockFile {
    /// All blocks, each of [`BLOCK_SIZE`]. What lies past the end is zero.
    blocks: Vec<Block>,
    size: u64,
    storing: Option<Changes>,
    sealed: Option<Changes>,
    open: Changes,
}

fn block_count(size: u64) -> usize {
    size.div_ceil(BLOCK_SIZE as u64) as usize
}

fn new_block(content: Option<&[u8]>) -> Result<Block, OutOfMemory> {
    let mut block = Vec::new();
    block
        .try_reserve_exact(BLOCK_SIZE)
        .map_err(|_| OutOfMemory)?;
    match content {
        Some(content) => block.extend_from_slice(content),
        None => block.resize(BLOCK_SIZE, 0),
    }
    Ok(block.into_boxed_slice())
}

impl BlockFile {
    /// The file as it was stored. `None` when the blocks do not fit the size.
    pub fn from_stored(size: u64, blocks: Vec<Vec<u8>>) -> Option<Self> {
        let whole = blocks.iter().all(|block| block.len() == BLOCK_SIZE);
        if !whole || blocks.len() != block_count(size) {
            return None;
        }
        Some(Self {
            blocks: blocks.into_iter().map(Vec::into_boxed_slice).collect(),
            size,
            open: Changes {
                old_size: size,
                ..Changes::default()
            },
            ..Self::default()
        })
    }

    pub fn size(&self) -> u64 {
        self.size
    }

    /// Read at `offset`, and say how many bytes there were.
    pub fn read(&self, target: &mut [u8], offset: u64) -> usize {
        let available = self.size.saturating_sub(offset);
        let length = target
            .len()
            .min(usize::try_from(available).unwrap_or(usize::MAX));
        let mut done = 0;
        while done < length {
            let (index, start) = position(offset + done as u64);
            let count = (BLOCK_SIZE - start).min(length - done);
            target[done..done + count].copy_from_slice(&self.blocks[index][start..start + count]);
            done += count;
        }
        length
    }

    /// Write at `offset`, and grow the file when needed. Nothing is written
    /// when there is no memory for it.
    pub fn write(&mut self, bytes: &[u8], offset: u64) -> Result<(), OutOfMemory> {
        if bytes.is_empty() {
            return Ok(());
        }
        let end = offset
            .checked_add(bytes.len() as u64)
            .filter(|end| usize::try_from(*end).is_ok())
            .ok_or(OutOfMemory)?;
        let old_count = self.blocks.len();
        let new_count = block_count(end).max(old_count);
        for index in position(offset).0..block_count(end).min(old_count) {
            self.keep_old_block(index)?;
        }
        let mut added = Vec::new();
        added
            .try_reserve_exact(new_count - old_count)
            .map_err(|_| OutOfMemory)?;
        for _ in old_count..new_count {
            added.push(new_block(None)?);
        }
        self.blocks
            .try_reserve(added.len())
            .map_err(|_| OutOfMemory)?;
        for index in old_count..new_count {
            self.open.old_blocks.entry(index).or_insert(None);
        }
        self.blocks.append(&mut added);

        let mut done = 0;
        while done < bytes.len() {
            let (index, start) = position(offset + done as u64);
            let count = (BLOCK_SIZE - start).min(bytes.len() - done);
            self.blocks[index][start..start + count].copy_from_slice(&bytes[done..done + count]);
            done += count;
        }
        self.size = self.size.max(end);
        Ok(())
    }

    /// Make the file shorter. A size past the end changes nothing.
    pub fn truncate(&mut self, size: u64) -> Result<(), OutOfMemory> {
        if size >= self.size {
            return Ok(());
        }
        let (last, tail) = position(size);
        if tail != 0 {
            self.keep_old_block(last)?;
            self.blocks[last][tail..].fill(0);
        }
        let kept = block_count(size);
        for (index, block) in self.blocks.drain(kept..).enumerate() {
            self.open
                .old_blocks
                .entry(kept + index)
                .or_insert(Some(block));
        }
        self.size = size;
        Ok(())
    }

    /// Empty the file, and the kept files next to it with the same write.
    pub fn clear(&mut self) -> Result<(), OutOfMemory> {
        self.truncate(0)?;
        self.open.clears_kept_files = true;
        Ok(())
    }

    fn keep_old_block(&mut self, index: usize) -> Result<(), OutOfMemory> {
        if !self.open.old_blocks.contains_key(&index) {
            let copy = new_block(Some(&self.blocks[index]))?;
            self.open.old_blocks.insert(index, Some(copy));
        }
        Ok(())
    }

    /// Whether something changed since the last [`Self::seal`].
    pub fn has_open_changes(&self) -> bool {
        !self.open.is_empty()
    }

    pub fn has_sealed_changes(&self) -> bool {
        self.sealed.is_some()
    }

    /// Whether the kept files are emptied by a write that has not begun.
    pub fn clear_is_waiting(&self) -> bool {
        self.sealed
            .as_ref()
            .is_some_and(|sealed| sealed.clears_kept_files)
    }

    pub fn is_storing(&self) -> bool {
        self.storing.is_some()
    }

    /// Set apart what changed so far, for the next write.
    pub fn seal(&mut self) {
        if self.open.is_empty() {
            return;
        }
        let open = std::mem::take(&mut self.open);
        self.open.old_size = self.size;
        match &mut self.sealed {
            None => self.sealed = Some(open),
            Some(sealed) => {
                sealed.clears_kept_files |= open.clears_kept_files;
                for (index, old_block) in open.old_blocks {
                    sealed.old_blocks.entry(index).or_insert(old_block);
                }
            }
        }
    }

    /// Begin to store the sealed changes. `None` when there are none, or when
    /// a write has not ended yet.
    pub fn begin_storing(&mut self) -> Option<BlocksToStore<'_>> {
        if self.storing.is_some() {
            return None;
        }
        let storing = self.storing.insert(self.sealed.take()?);
        let blocks = storing
            .old_blocks
            .keys()
            .map(|index| {
                // A block that changed again since: its content at the seal.
                let content = match self.open.old_blocks.get(index) {
                    Some(old_block) => old_block.as_deref(),
                    None => self.blocks.get(*index).map(|block| &**block),
                };
                (*index, content)
            })
            .collect();
        Some(BlocksToStore {
            file_size: self.open.old_size,
            blocks,
            clears_kept_files: storing.clears_kept_files,
        })
    }

    /// The write that was begun is stored.
    pub fn stored(&mut self) {
        self.storing = None;
    }

    /// Go back to what is stored: undo every layer, newest first.
    pub fn undo(&mut self) {
        let open = std::mem::take(&mut self.open);
        let layers = [Some(open), self.sealed.take(), self.storing.take()];
        for layer in layers.into_iter().flatten() {
            self.blocks.truncate(block_count(layer.old_size));
            for (index, old_block) in layer.old_blocks {
                let Some(old_block) = old_block else { continue };
                // The blocks a truncation took are the last ones, in order.
                match self.blocks.get_mut(index) {
                    Some(block) => *block = old_block,
                    None => self.blocks.push(old_block),
                }
            }
            self.size = layer.old_size;
        }
        self.open.old_size = self.size;
    }
}

/// The block that holds `offset`, and the place in it.
fn position(offset: u64) -> (usize, usize) {
    let block_size = BLOCK_SIZE as u64;
    (
        (offset / block_size) as usize,
        (offset % block_size) as usize,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLOCK: u64 = BLOCK_SIZE as u64;

    /// A stored file of `count` blocks, each filled with its number plus one.
    fn stored_file(count: usize) -> BlockFile {
        let blocks = (0..count).map(|index| vec![index as u8 + 1; BLOCK_SIZE]);
        BlockFile::from_stored(count as u64 * BLOCK, blocks.collect()).unwrap()
    }

    fn content(file: &BlockFile) -> Vec<u8> {
        let mut bytes = vec![0; file.size() as usize];
        assert_eq!(file.read(&mut bytes, 0), bytes.len());
        bytes
    }

    #[test]
    fn only_changed_blocks_are_stored() {
        let mut file = stored_file(4);
        // Over the edge of blocks 1 and 2.
        file.write(&[9, 9], 2 * BLOCK - 1).unwrap();
        file.seal();
        let write = file.begin_storing().unwrap();
        let numbers: Vec<_> = write.blocks.iter().map(|(index, _)| *index).collect();
        assert_eq!(numbers, [1, 2]);
        assert_eq!(write.blocks[0].1.unwrap()[BLOCK_SIZE - 1], 9);
        assert_eq!(write.blocks[1].1.unwrap()[..2], [9, 3]);
        file.stored();
        file.seal();
        assert_eq!(file.begin_storing(), None);
    }

    #[test]
    fn a_write_holds_the_content_at_its_seal() {
        let mut file = stored_file(2);
        file.write(&[7], 0).unwrap();
        file.write(&[7], 2 * BLOCK).unwrap();
        file.seal();
        // Newer changes, before the write begins.
        file.write(&[8], 0).unwrap();
        file.truncate(BLOCK).unwrap();
        let write = file.begin_storing().unwrap();
        assert_eq!(write.file_size, 2 * BLOCK + 1);
        assert_eq!(write.blocks[0].1.unwrap()[0], 7);
        assert_eq!(write.blocks[1].0, 2);
        assert_eq!(write.blocks[1].1.unwrap()[0], 7);
        file.stored();
        // The next write holds the newer ones, and the blocks that are gone.
        file.seal();
        let write = file.begin_storing().unwrap();
        assert_eq!(write.file_size, BLOCK);
        assert_eq!(write.blocks[0].1.unwrap()[0], 8);
        assert_eq!(write.blocks[1..], [(1, None), (2, None)]);
    }

    #[test]
    fn undo_takes_back_the_write_and_everything_newer() {
        let mut file = stored_file(3);
        let before = content(&file);
        file.write(&[7; 10], BLOCK - 5).unwrap();
        file.seal();
        file.begin_storing().unwrap();
        // Waiting: shorter, then longer than ever.
        file.truncate(BLOCK / 2).unwrap();
        file.write(&[8; 10], 5 * BLOCK).unwrap();
        file.seal();
        // Newest.
        file.truncate(BLOCK + 3).unwrap();
        file.write(&[9], 0).unwrap();
        file.undo();
        assert!(content(&file) == before);
        assert!(!file.is_storing() && !file.has_sealed_changes() && !file.has_open_changes());
    }

    #[test]
    fn undo_stops_at_what_is_stored() {
        let mut file = stored_file(1);
        file.write(&[7], 0).unwrap();
        file.seal();
        file.begin_storing().unwrap();
        file.write(&[8], 0).unwrap();
        file.stored();
        file.undo();
        assert_eq!(content(&file)[0], 7);
    }

    #[test]
    fn what_a_truncation_cut_off_does_not_come_back() {
        let mut file = stored_file(2);
        file.truncate(10).unwrap();
        file.write(&[9], BLOCK).unwrap();
        let bytes = content(&file);
        assert_eq!(bytes[9], 1);
        assert!(bytes[10..BLOCK_SIZE].iter().all(|byte| *byte == 0));
        assert_eq!(bytes[BLOCK_SIZE], 9);
    }

    #[test]
    fn blocks_that_do_not_fit_the_size_are_refused() {
        assert!(BlockFile::from_stored(BLOCK + 1, vec![vec![0; BLOCK_SIZE]]).is_none());
        assert!(BlockFile::from_stored(5, vec![vec![0; 5]]).is_none());
    }
}
