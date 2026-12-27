use std::ops::Range;

/// Horizontal mapping shared by the ruler, tracks and pointer input.
/// At the end of a u32 timeline even a single f32 rounding of the scroll
/// offset loses hundreds of cells. Only convert to f32 in viewport space.
#[derive(Clone, Copy, Debug)]
pub(super) struct FrameAxis {
    left: f32,
    right: f32,
    scroll: f64,
    step: f64,
}

impl FrameAxis {
    pub(super) fn new(left: f32, right: f32, scroll: f64, width: f32) -> Self {
        Self {
            left,
            right: right.max(left),
            scroll,
            step: f64::from(width),
        }
    }

    pub(super) fn x(self, frame: u32) -> f32 {
        self.position(f64::from(frame))
    }

    pub(super) fn center(self, frame: u32) -> f32 {
        self.position(f64::from(frame) + 0.5)
    }

    pub(super) fn position(self, frame: f64) -> f32 {
        let local = frame * self.step - self.scroll;
        // Keep offscreen endpoints outside the clip, but don't ask egui to
        // tessellate a billion-frame hold or loop over all its film perforations.
        const BLEED: f32 = 128.0;
        (self.left + local as f32).clamp(self.left - BLEED, self.right + BLEED)
    }

    pub(super) fn frame_at(self, x: f32) -> f64 {
        (self.scroll + f64::from(x - self.left)) / self.step
    }

    pub(super) fn hit(self, x: f32, count: u32) -> Option<u32> {
        let frame = self.frame_at(x);
        (x >= self.left && (0.0..f64::from(count)).contains(&frame)).then_some(frame as u32)
    }

    pub(super) fn visible(self, clip: egui::Rect, count: u32) -> Range<u32> {
        let left = clip.left().max(self.left);
        let right = clip.right().min(self.right);
        if right <= left || self.frame_at(left) > f64::from(count) {
            return 0..0;
        }
        // Include one neighbouring cell for separators and key markers.
        let start = (self.frame_at(left).floor() as u32).saturating_sub(1);
        let end = (self.frame_at(right).ceil() as u32).saturating_add(1);
        start.min(count)..end.min(count)
    }

    pub(super) fn glide(self, ctx: &egui::Context, id: egui::Id, frame: u32, secs: f32) -> f64 {
        let viewport = f64::from(self.right - self.left) / self.step;
        super::look::glide_to(ctx, id, f64::from(frame), secs, viewport)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_cells_stay_distinct_at_every_zoom() {
        for width in [4.0, 7.375, 12.0, 27.123, 64.0] {
            let last = u32::MAX - 1;
            let scroll = f64::from(last - 7) * f64::from(width) + 0.5;
            let axis = FrameAxis::new(176.0, 800.0, scroll, width);
            let clip = egui::Rect::from_min_max(egui::pos2(176.0, 0.0), egui::pos2(800.0, 26.0));
            assert_eq!(axis.visible(clip, u32::MAX), last - 8..u32::MAX);
            for frame in last - 7..=last {
                let center = axis.center(frame);
                assert_eq!(axis.hit(center, u32::MAX), Some(frame));
                assert!((axis.x(frame + 1) - axis.x(frame) - width).abs() < 0.001);
                assert!((axis.frame_at(center) - f64::from(frame) - 0.5).abs() < 0.0001);
            }
            assert_eq!(axis.hit(175.0, u32::MAX), None);
            assert_eq!(axis.hit(axis.x(u32::MAX) + 0.1, u32::MAX), None);
        }
    }
}
