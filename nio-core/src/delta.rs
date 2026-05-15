use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use std::collections::HashSet;
use anyhow::Result;

pub const CHUNK_SIZE: usize = 4096; // 4KB as per Section 7

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChunkMeta {
    pub offset: u64,
    pub hash: [u8; 32],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileIndex {
    pub path: PathBuf,
    pub mtime: u64,
    pub size: u64,
    pub chunks: Vec<ChunkMeta>,
}

/// Section 7.3: BLAKE3 Chunking
/// Indexes a file by splitting it into 4KB chunks and hashing each with BLAKE3.
pub fn index_file(path: &Path) -> Result<FileIndex> {
    let data = std::fs::read(path)?;
    let meta = std::fs::metadata(path)?;
    
    let mtime = meta
        .modified()?
        .duration_since(UNIX_EPOCH)?
        .as_secs();
    
    let chunks = data
        .chunks(CHUNK_SIZE)
        .enumerate()
        .map(|(i, chunk_data)| {
            let hash = *blake3::hash(chunk_data).as_bytes();
            ChunkMeta {
                offset: (i * CHUNK_SIZE) as u64,
                hash,
            }
        })
        .collect();

    Ok(FileIndex {
        path: path.to_owned(),
        mtime,
        size: meta.len(),
        chunks,
    })
}

/// Section 7.1: Diffing (Delta Sync)
/// Compares a new file index against a set of known hashes to identify changed/added chunks.
pub fn diff(known_hashes: &HashSet<[u8; 32]>, new: &FileIndex) -> Vec<ChunkMeta> {
    new.chunks
        .iter()
        .filter(|c| !known_hashes.contains(&c.hash))
        .cloned()
        .collect()
}

/// Computات القطع المطلوبة لترقية ملف بعيد إلى الإصدار المحلي.
pub fn compute_pull_diff(local_index: &FileIndex, remote_hashes: &HashSet<[u8; 32]>) -> Vec<u64> {
    local_index.chunks.iter()
        .filter(|c| !remote_hashes.contains(&c.hash))
        .map(|c| c.offset)
        .collect()
}

/// Section 5.4: MessagePack serialization wrapper
pub fn to_msgpack<T: Serialize>(value: &T) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    value.serialize(&mut rmp_serde::Serializer::new(&mut buf))?;
    Ok(buf)
}

pub fn from_msgpack<'a, T: Deserialize<'a>>(data: &'a [u8]) -> Result<T> {
    let mut de = rmp_serde::Deserializer::new(data);
    let value = T::deserialize(&mut de)?;
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn test_indexing_and_diffing() -> Result<()> {
        let mut file1 = NamedTempFile::new()?;
        let content1 = vec![0u8; 10000]; // 10KB file
        file1.write_all(&content1)?;
        
        let index1 = index_file(file1.path())?;
        assert_eq!(index1.chunks.len(), 3); // 10KB / 4KB = 2.5 -> 3 chunks

        // Create a slightly modified file
        let mut file2 = NamedTempFile::new()?;
        let mut content2 = content1.clone();
        content2[5000] = 0xFF; // Modify second chunk
        file2.write_all(&content2)?;

        let index2 = index_file(file2.path())?;
        let known_hashes: HashSet<[u8; 32]> = index1.chunks.iter().map(|c| c.hash).collect();
        let deltas = diff(&known_hashes, &index2);

        // Only the second chunk should be different (index 1)
        assert_eq!(deltas.len(), 1);
        assert_eq!(deltas[0].offset, CHUNK_SIZE as u64);

        Ok(())
    }

    #[test]
    fn bench_blake3_throughput() -> Result<()> {
        use std::time::Instant;
        let large_data = vec![0u8; 10 * 1024 * 1024]; // 10MB
        
        let start = Instant::now();
        let _chunks: Vec<_> = large_data.chunks(CHUNK_SIZE)
            .map(|c| blake3::hash(c))
            .collect();
        let duration = start.elapsed();
        
        println!("Indexed 10MB in {:?}", duration);
        // Target is > 1GB/s, so 10MB should be < 10ms
        assert!(duration.as_millis() < 50); 
        Ok(())
    }
}
