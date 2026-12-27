//! One movie-frame sample shared by preview, baking and live playback.
use q0s_format::v2::{ForceKind, ForceSettings, Layer, LayerKind, ProjectV2, Transform2D};

#[derive(Debug, Clone, Copy)]
pub struct Field {
    pub settings: ForceSettings,
    pub pose: Transform2D,
    direction: [f32; 2],
    cone_cos: f32,
}

impl Field {
    pub fn new(settings: ForceSettings, pose: Transform2D) -> Self {
        Self {
            settings,
            pose,
            direction: [pose.rotation.cos(), pose.rotation.sin()],
            cone_cos: (f32::from(settings.options.arc_degrees) * 0.5)
                .to_radians()
                .cos(),
        }
    }

    // Keep both placement scales positive even on a zero-strength key.
    pub fn radius(self) -> f32 {
        (self.pose.sx * 100.0).clamp(1.0, 100000.0)
    }
    pub fn strength(self) -> f32 {
        ((self.pose.sy - 1.0) * 1000.0).clamp(0.0, 100000.0)
    }

    pub fn on_layer(layer: &Layer, settings: ForceSettings, frame: u32) -> Option<(usize, Self)> {
        if layer.timeline_frame_count.is_some_and(|end| frame >= end) {
            return None;
        }
        let active = q0s_format::raster::active_placement_motion_at(layer, frame);
        let [state] = active.as_slice() else {
            return None;
        };
        Some((state.index, Self::new(settings, state.transform)))
    }

    fn sample(self, point: [f32; 2], dt: f32, first: bool) -> [f32; 2] {
        let mut amount = self.strength()
            * if self.settings.impulse {
                if !first {
                    return [0.0; 2];
                }
                1.0
            } else {
                dt
            };
        let (x, y) = (point[0] - self.pose.tx, point[1] - self.pose.ty);
        let distance = (x * x + y * y).sqrt();
        let o = self.settings.options;
        if o.reverse {
            amount = -amount;
        }
        if o.arc_degrees < 360
            && x * self.direction[0] + y * self.direction[1] < distance * self.cone_cos
        {
            return [0.; 2];
        }
        if !self.settings.global {
            let radius = self.radius();
            if distance >= radius || distance < radius * f32::from(o.inner_percent) * 0.01 {
                return [0.0; 2];
            }
            if self.settings.falloff > 0 {
                let t = ((radius - distance) / (radius * f32::from(self.settings.falloff) * 0.01))
                    .min(1.0);
                amount *= t * t * (3.0 - 2.0 * t);
            }
        }
        let [dx, dy] = match self.settings.kind {
            ForceKind::Wind | ForceKind::Gravity => self.direction,
            ForceKind::Explosion if distance < 0.001 => self.direction,
            _ if distance < 0.001 => return [0.0; 2],
            ForceKind::Explosion => [x / distance, y / distance],
            ForceKind::Attraction => [-x / distance, -y / distance],
            ForceKind::Vortex => [-y / distance, x / distance],
        };
        [dx * amount, dy * amount]
    }
}

pub fn fields_at(project: &ProjectV2, owner: u16, frame: u32, entered: bool) -> Vec<Field> {
    let mut fields = Vec::new();
    if project.layer_metadata.is_empty() {
        return fields;
    }
    if let Some(q) = project.q0rgs.iter().find(|q| q.q0rg_id == owner) {
        for layer in &q.layers {
            let LayerKind::Force(settings) = project.layer_metadata(owner, layer.layer_id).kind
            else {
                continue;
            };
            if !project.layer_is_visible(owner, layer.layer_id) {
                continue;
            }
            if let Some((i, field)) = Field::on_layer(layer, settings, frame) {
                let age = frame.saturating_sub(layer.placements[i].frame);
                let repeat = settings.options.repeat;
                if !settings.impulse
                    || (entered && (age == 0 || (repeat > 0 && age % u32::from(repeat) == 0)))
                {
                    fields.push(field);
                }
            }
        }
    }
    fields
}

pub(crate) fn delta(
    fields: &[Field],
    point: [f32; 2],
    dt: f32,
    first: bool,
    accepts: impl Fn(ForceSettings) -> bool,
) -> [f32; 2] {
    let mut total = [0.0; 2];
    for field in fields {
        if accepts(field.settings) {
            let [x, y] = field.sample(point, dt, first);
            total[0] += x;
            total[1] += y;
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn force_sector_hollow_reverse() {
        let mut s = ForceSettings::new(ForceKind::Wind);
        s.options.inner_percent = 20;
        s.options.arc_degrees = 60;
        s.options.reverse = true;
        let f = Field::new(
            s,
            Transform2D {
                sy: 2.,
                ..Transform2D::IDENTITY
            },
        );
        assert_eq!(f.sample([10., 0.], 1., true), [0.; 2]);
        assert_eq!(f.sample([0., 30.], 1., true), [0.; 2]);
        assert_eq!(f.sample([30., 0.], 1., true), [-1000., 0.]);
    }

    #[test]
    fn force_local_fade_rotated_wind_radial_and_impulse() {
        let mut cfg = ForceSettings::new(ForceKind::Wind);
        cfg.falloff = 50;
        let pose = Transform2D {
            sy: 2.0,
            rotation: std::f32::consts::FRAC_PI_2,
            ..Transform2D::IDENTITY
        };
        let field = Field::new(cfg, pose);
        assert_eq!(field.sample([101., 0.], 0.1, true), [0., 0.]);
        assert!((field.sample([75., 0.], 0.1, false)[1] - 50.).abs() < 0.01);
        cfg.kind = ForceKind::Attraction;
        assert_eq!(
            Field::new(cfg, pose).sample([25., 0.], 0.1, true),
            [-100., 0.]
        );
        cfg.kind = ForceKind::Vortex;
        assert_eq!(
            Field::new(cfg, pose).sample([25., 0.], 0.1, true),
            [0., 100.]
        );
        cfg.kind = ForceKind::Explosion;
        cfg.impulse = true;
        assert_eq!(
            Field::new(cfg, pose).sample([25., 0.], 0.1, true),
            [1000., 0.]
        );
        assert_eq!(
            Field::new(cfg, pose).sample([25., 0.], 0.1, false),
            [0., 0.]
        );
    }
}
