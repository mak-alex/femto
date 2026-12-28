//! Binary pipes for scripts/x4-sim. The launcher creates an isolated card.
use folioink_x4::{FRAME_SIZE, Reader};
use std::{
    io::{self, Read, Write},
    path::Path,
    time::Instant,
};

fn main() -> io::Result<()> {
    // Do not run the desktop protocol in a checkout or on a mounted card.
    if !Path::new(".folioink-simulation").is_file() || !Path::new("card").is_dir() {
        return Err(io::Error::other("start with scripts/x4-sim"));
    }
    let mut reader = Reader::new();
    reader.set_card("card");
    let mut pixels = [0; FRAME_SIZE];
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut key = [0u8];
    loop {
        let started = Instant::now();
        match key[0] {
            0 => reader.init(&mut pixels, true),
            1..=7 => reader.key(&mut pixels, key[0]),
            _ => break,
        }
        reader.refresh_interval();
        output.write_all(&(started.elapsed().as_micros() as u64).to_le_bytes())?;
        output.write_all(&pixels)?;
        output.flush()?;
        if input.read(&mut key)? == 0 || key[0] == 0 {
            break;
        }
    }
    reader.suspend();
    Ok(())
}
