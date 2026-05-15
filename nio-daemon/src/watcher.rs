use notify::{Watcher, RecursiveMode, Event, Config};
use std::path::PathBuf;
use tokio::sync::mpsc;
use anyhow::Result;

pub struct FsWatcher {
    watcher: notify::RecommendedWatcher,
}

impl FsWatcher {
    pub fn new(tx: mpsc::Sender<PathBuf>) -> Result<Self> {
        let watcher = notify::RecommendedWatcher::new(
            move |res| {
                if let Ok(event) = res {
                    let event: Event = event;
                    // Only trigger for data-changing events (modify, create, rename)
                    if event.kind.is_modify() || event.kind.is_create() {
                        for path in event.paths {
                            let _ = tx.blocking_send(path);
                        }
                    }
                }
            },
            Config::default(),
        )?;

        Ok(Self { watcher })
    }

    pub fn watch(&mut self, path: PathBuf) -> Result<()> {
        self.watcher.watch(&path, RecursiveMode::Recursive)?;
        Ok(())
    }
}
