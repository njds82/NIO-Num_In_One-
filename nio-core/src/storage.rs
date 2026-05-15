use std::path::{Path, PathBuf};
use std::fs;
use anyhow::Result;
use crate::delta::FileIndex;

pub struct ShadowStore {
    root: PathBuf,
}

impl ShadowStore {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    /// Section 3.3: Stores a file index in .numinoneStwo/index/
    pub fn save_index(&self, device_id: &str, index: &FileIndex) -> Result<()> {
        let path_hash = blake3::hash(index.path.to_string_lossy().as_bytes()).to_hex();
        let index_dir = self.root.join("index").join(device_id);
        
        if !index_dir.exists() {
            fs::create_dir_all(&index_dir)?;
        }

        let index_path = index_dir.join(path_hash.as_str());
        let data = rmp_serde::to_vec(index)?;
        fs::write(index_path, data)?;
        
        Ok(())
    }

    pub fn get_index(&self, device_id: &str, file_path: &Path) -> Result<Option<FileIndex>> {
        let path_hash = blake3::hash(file_path.to_string_lossy().as_bytes()).to_hex();
        let index_path = self.root.join("index").join(device_id).join(path_hash.as_str());

        if !index_path.exists() {
            return Ok(None);
        }

        let data = fs::read(index_path)?;
        let index: FileIndex = rmp_serde::from_slice(&data)?;
        Ok(Some(index))
    }

    /// Stores raw chunks in .numinoneStwo/objects/ (Content-Addressable)
    pub fn store_chunk(&self, hash: [u8; 32], data: &[u8]) -> Result<()> {
        let hash_hex = blake3::Hash::from(hash).to_hex();
        let obj_dir = self.root.join("objects").join(&hash_hex.as_str()[..2]);
        let obj_path = obj_dir.join(&hash_hex.as_str()[2..]);

        if !obj_dir.exists() {
            fs::create_dir_all(&obj_dir)?;
        }

        if !obj_path.exists() {
            fs::write(obj_path, data)?;
        }

        Ok(())
    }

    pub fn get_chunk(&self, hash: [u8; 32]) -> Result<Vec<u8>> {
        let hash_hex = blake3::Hash::from(hash).to_hex();
        let obj_path = self.root
            .join("objects")
            .join(&hash_hex.as_str()[..2])
            .join(&hash_hex.as_str()[2..]);

        if !obj_path.exists() {
            return Err(anyhow::anyhow!("Chunk not found: {}", hash_hex));
        }

        Ok(fs::read(obj_path)?)
    }

    /// Section 11: Atomic Write
    /// Reconstructs a file from chunks in a temporary location before renaming it to the final destination.
    pub fn reconstruct_to(&self, index: &FileIndex, destination: &Path) -> Result<()> {
        use std::io::{Write, Seek, SeekFrom};

        let tmp_path = destination.with_extension("nio_tmp");
        
        // Ensure parent directory exists
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }

        let mut file = fs::File::create(&tmp_path)?;
        
        // Pre-allocate space if possible (optional but good for performance)
        file.set_len(index.size)?;

        for chunk in &index.chunks {
            let data = self.get_chunk(chunk.hash)?;
            file.seek(SeekFrom::Start(chunk.offset))?;
            file.write_all(&data)?;
        }
        
        // Ensure everything is flushed to disk before rename
        file.sync_all()?;
        drop(file); // Close file before rename

        fs::rename(&tmp_path, destination)?;
        
        Ok(())
    }

    /// High-level ingestion: Index file, store chunks, and save index.
    pub fn ingest_file(&self, device_id: &str, path: &Path) -> Result<FileIndex> {
        let index = crate::delta::index_file(path)?;
        
        // Since we have the index, we know where chunks are in the original file
        let data = fs::read(path)?;
        for chunk in &index.chunks {
            let start = chunk.offset as usize;
            let end = std::cmp::min(data.len(), start + crate::delta::CHUNK_SIZE);
            self.store_chunk(chunk.hash, &data[start..end])?;
        }

        self.save_index(device_id, &index)?;
        Ok(index)
    }
}
