//! One local draft, independent of project autosaves. Coalesce quick edits
//! off the UI thread and flush the last snapshot when the editor exits.
use super::*;
use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicU64, Ordering},
    mpsc,
};
use std::thread::JoinHandle;

const FAILED: u64 = u64::MAX;

#[derive(Default)]
pub(super) struct Draft {
    path: Option<PathBuf>,
    worker: Option<(mpsc::Sender<(u64, Book)>, JoinHandle<()>)>,
    revision: u64,
    saved: Arc<AtomicU64>,
}

impl Draft {
    pub fn load() -> (Self, Book) {
        let Some(path) = crate::settings::Settings::path() else {
            return Default::default();
        };
        Self::at(path.with_file_name("flipbook-v1.json"))
    }

    fn at(path: PathBuf) -> (Self, Book) {
        let mut draft = Self::default();
        let book = match std::fs::read(&path) {
            Ok(bytes) => serde_json::from_slice::<Book>(&bytes).ok().filter(valid),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(Book::default()),
            Err(_) => None,
        };
        if let Some(book) = book {
            draft.path = Some(path);
            (draft, book)
        } else {
            // Don't overwrite a draft that another version might still read.
            draft.saved.store(FAILED, Ordering::Relaxed);
            (draft, Book::default())
        }
    }

    pub fn save(&mut self, book: &Book) {
        if let Some(path) = self.path.take() {
            let (tx, rx) = mpsc::channel::<(u64, Book)>();
            let saved = self.saved.clone();
            let worker = std::thread::Builder::new()
                .name("flipbook-draft".into())
                .spawn(move || {
                    while let Ok(mut latest) = rx.recv() {
                        while let Ok(next) = rx.recv_timeout(std::time::Duration::from_millis(420))
                        {
                            latest = next;
                        }
                        let (revision, book) = latest;
                        let result = (|| -> std::io::Result<()> {
                            if let Some(dir) = path.parent() {
                                std::fs::create_dir_all(dir)?;
                            }
                            let bytes = serde_json::to_vec(&book)?;
                            crate::file_io::write_bytes_atomic(&path, &bytes)
                        })();
                        saved.store(
                            if result.is_ok() { revision } else { FAILED },
                            Ordering::Relaxed,
                        );
                    }
                });
            if let Ok(handle) = worker {
                self.worker = Some((tx, handle));
            } else {
                self.saved.store(FAILED, Ordering::Relaxed);
            }
        }
        if let Some((tx, _)) = &self.worker {
            self.revision += 1;
            if tx.send((self.revision, book.clone())).is_err() {
                self.saved.store(FAILED, Ordering::Relaxed);
            }
        }
    }

    pub fn status(&self, ui: &Ui) -> &'static str {
        match self.saved.load(Ordering::Relaxed) {
            FAILED => "Draft not saved",
            n if n != self.revision => {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(250));
                "Saving draft…"
            }
            _ if self.worker.is_none() && self.path.is_none() => "Session only",
            _ => "Local draft",
        }
    }
}

impl Drop for Draft {
    fn drop(&mut self) {
        if let Some((sender, handle)) = self.worker.take() {
            drop(sender);
            let _ = handle.join();
        }
    }
}

fn valid(b: &Book) -> bool {
    (1..=60).contains(&b.fps)
        && b.current < MAX_SHEETS
        && b.sheets.len() <= MAX_SHEETS
        && b.sheets.iter().all(|sheet| {
            (1..=MAX_HOLD).contains(&sheet.hold)
                && sheet.lines.len() <= MAX_LINES
                && sheet.lines.iter().all(|line| {
                    (1.0..=64.).contains(&line.width)
                        && (1..=MAX_POINTS).contains(&line.points.len())
                        && line.points.iter().all(|p| {
                            Rect::from_min_size(Pos2::ZERO, SIZE)
                                .expand(0.01)
                                .contains(*p)
                        })
                })
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_flushes_the_latest_edit_and_bad_data_is_preserved() {
        let root = crate::autosave::test_support::TestDir::new("flipbook");
        let path = root.0.join("sketch.json");
        let mut book = example::bounce(true);
        {
            let (mut draft, _) = Draft::at(path.clone());
            draft.save(&book);
            book.sheets[4].hold = 3;
            book.fps = 21;
            draft.save(&book);
        }
        let (_, restored) = Draft::at(path.clone());
        assert_eq!(restored.fps, 21);
        assert_eq!(restored.duration(), 22);
        assert_eq!(
            restored.sheets[1].lines[2].points,
            book.sheets[1].lines[2].points
        );
        book.fps = 0;
        let bad = serde_json::to_vec(&book).unwrap();
        std::fs::write(&path, &bad).unwrap();
        let (mut draft, empty) = Draft::at(path.clone());
        assert!(empty.sheets.is_empty());
        draft.save(&empty);
        drop(draft);
        assert_eq!(std::fs::read(path).unwrap(), bad);
    }
}
