//! cargo run -p q0fla --example export_fla -- source.q1s destination.fla
use std::{env, fs, io::Write, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args_os().skip(1).map(PathBuf::from).collect();
    let [source, destination] = args.as_slice() else {
        return Err("expected input.q1s output.fla".into());
    };
    if !destination
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("fla"))
    {
        return Err("destination must end in .fla".into());
    }
    let project = q0s_format::v2::parse(&fs::read(source)?)?;
    let stem = destination
        .file_stem()
        .and_then(|n| n.to_str())
        .unwrap_or("movie");
    let (bytes, report) = q0fla::export_fla_named(&project, stem)?;
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(destination)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    println!(
        "{} bytes, {} scenes, {} symbols, {} bitmaps, {} sounds, {} baked frames",
        bytes.len(),
        report.scenes,
        report.symbols,
        report.bitmaps,
        report.sounds,
        report.baked_frames
    );
    for message in report.warnings {
        eprintln!("{message}")
    }
    Ok(())
}
