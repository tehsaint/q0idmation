//! Use the editor's normal encoder with an independent, immutable snapshot.
//! Saving a doodle must not change or start the user's regular export queue.
use super::*;
use crate::q0enc::{ExportFormat, JobState, Q0EncState};
use std::path::Path;

#[derive(Default)]
pub(super) struct Export {
    queue: Option<Box<Q0EncState>>,
    result: Option<Result<String, String>>,
}

impl Export {
    fn start(&mut self, book: &Book, path: &Path) -> Result<(), String> {
        let project = book.project();
        let mut queue = Box::new(Q0EncState::default());
        queue.open_for_project(&project, None);
        queue.select_format(ExportFormat::Gif, None);
        queue.output_text = path.display().to_string();
        queue.enqueue(&project)?;
        queue.start_queue();
        self.queue = Some(queue);
        Ok(())
    }

    pub(super) fn button(&mut self, ui: &mut Ui, book: &Book) {
        if let Some(queue) = &mut self.queue {
            let job = &queue.queue[0];
            if ui
                .small_button(format!("GIF  {:.0}%  ×", job.progress() * 100.))
                .on_hover_text("Cancel GIF export")
                .clicked()
            {
                queue.cancel_job(job.id);
            }
        } else if let Some(result) = self.result.as_ref() {
            let (label, detail) = match result {
                Ok(path) => ("GIF saved  ×", path),
                Err(reason) => ("Export failed  ×", reason),
            };
            if ui.small_button(label).on_hover_text(detail).clicked() {
                self.result = None;
            }
        } else if book.has_ink()
            && ui
                .small_button("Save GIF")
                .on_hover_text("Export a looping GIF at 640 × 360")
                .clicked()
        {
            let output = if crate::platform::EXPORTS_IN_APP {
                crate::platform::exports_dir().map(|dir| dir.join("Flipbook.gif"))
            } else {
                crate::platform::FileDialog::new()
                    .set_file_name("Flipbook.gif")
                    .add_filter("GIF animation", &["gif"])
                    .save_file()
            };
            if let Some(path) = output {
                if let Err(e) = self.start(book, &path) {
                    self.result = Some(Err(e));
                }
            }
        }
    }
}

impl Flipbook {
    pub(crate) fn poll_export(&mut self, ctx: &egui::Context) {
        let Some(queue) = self.export.queue.as_mut() else {
            return;
        };
        queue.poll_events();
        let job = &queue.queue[0];
        self.export.result = match &job.state {
            JobState::Pending | JobState::Running => {
                ctx.request_repaint_after(std::time::Duration::from_millis(120));
                return;
            }
            JobState::Failed(e) => Some(Err(e.clone())),
            JobState::Completed => Some(Ok(job.output_path.display().to_string())),
            JobState::Cancelled => None,
        };
        self.export.queue = None;
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gif_uses_the_whole_snapshot_even_if_drawing_continues() {
        let root = crate::autosave::test_support::TestDir::new("flipbook-gif");
        let path = root.0.join("loop.gif");
        let mut pad = Flipbook::default();
        pad.book = example::bounce(true);
        pad.book.sheets.truncate(2);
        pad.book.sheets[0].hold = 2;
        pad.export.start(&pad.book, &path).unwrap();
        pad.book = Book::default();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(45);
        let ctx = egui::Context::default();
        while pad.export.queue.is_some() {
            assert!(std::time::Instant::now() < deadline);
            pad.poll_export(&ctx);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(pad.export.result.unwrap().is_ok());
        let mut decoder = gif::DecodeOptions::new();
        decoder.set_color_output(gif::ColorOutput::RGBA);
        let mut gif = decoder
            .read_info(std::fs::File::open(&path).unwrap())
            .unwrap();
        assert_eq!((gif.width(), gif.height()), (640, 360));
        let mut frames = Vec::new();
        let mut delay = 0;
        while let Some(frame) = gif.read_next_frame().unwrap() {
            delay += frame.delay;
            frames.push(frame.buffer.to_vec());
        }
        assert_eq!(frames.len(), 3);
        assert_eq!(delay, 25);
        assert!(frames[0] == frames[1]);
        assert!(frames[1] != frames[2]);
    }
}
