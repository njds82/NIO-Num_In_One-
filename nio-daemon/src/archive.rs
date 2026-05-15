use std::path::{Path};
use std::fs::File;
use anyhow::Result;

/// Section 8: File Rotation & Recovery
/// Implements the rotation logic: limit.tar -> deleted, (n).tar -> (n+1).tar
pub fn rotate_file(path: &Path, archive_dir: &Path, limit: usize) -> Result<()> {
    if !archive_dir.exists() {
        std::fs::create_dir_all(archive_dir)?;
    }

    // Shift existing archives: (n).tar -> (n+1).tar
    for i in (1..limit).rev() {
        let old = archive_dir.join(format!("{}.tar", i));
        let new = archive_dir.join(format!("{}.tar", i + 1));
        if old.exists() {
            if i + 1 > limit {
                std::fs::remove_file(&old)?;
            } else {
                std::fs::rename(&old, &new)?;
            }
        }
    }

    // Move current file to 1.tar (packaged as tar for metadata preservation)
    let dest = archive_dir.join("1.tar");
    let file = File::create(&dest)?;
    let mut ar = tar::Builder::new(file);
    
    let file_name = path.file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown");
        
    ar.append_path_with_name(path, file_name)?;
    ar.finish()?;
    
    Ok(())
}
