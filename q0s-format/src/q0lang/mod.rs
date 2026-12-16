pub mod compiler;
pub mod parser;
pub mod printer;
pub mod runtime;

const SOUND_USAGE: &str =
    "expects a whole audio asset id (1 to 65535) and an optional whole volume (0 to 100)";

fn valid_sound_argument(index: usize, number: f64) -> bool {
    number.fract() == 0.0
        && match index {
            0 => (1.0..=f64::from(u16::MAX)).contains(&number),
            1 => (0.0..=100.0).contains(&number),
            _ => false,
        }
}
