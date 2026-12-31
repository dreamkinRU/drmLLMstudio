use std::io::{self, Read, Write};
use std::path::Path;
use tinyasr::{Event, Models, Session, Word};
use super::render;

const FRAME_BYTES: usize = 640;
const MAX_FRAMES: usize = 3000; // 60 seconds; one session, bounded.

fn read_frame<R: Read>(reader: &mut R, frame: &mut [u8; FRAME_BYTES]) -> io::Result<bool> {
    let mut offset = 0;
    while offset < frame.len() {
        match reader.read(&mut frame[offset..]) {
            Ok(0) if offset == 0 => return Ok(false),
            Ok(0) => return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "partial PCM frame")),
            Ok(n) => offset += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(true)
}

fn snapshot<W: Write>(out: &mut W, kind: &str, text: &str) -> io::Result<()> {
    // Hex UTF-8 keeps arbitrary words, newlines and tabs out of line framing.
    if text.len() > 65536 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "transcript limit"));
    }
    write!(out, "{kind}\t")?;
    for b in text.bytes() {
        write!(out, "{b:02x}")?;
    }
    writeln!(out)?;
    out.flush()
}

#[derive(Default)]
struct Projection {
    committed: Vec<Word>,
}

impl Projection {
    fn events<W: Write>(&mut self, events: Vec<Event>, out: &mut W) -> io::Result<()> {
        for event in events {
            match event {
                Event::Commit(words) => {
                    self.committed.extend(words);
                    snapshot(out, "partial", &render(&self.committed))?;
                }
                Event::Replace(words) => {
                    self.committed = words;
                    snapshot(out, "partial", &render(&self.committed))?;
                }
                Event::Partial { mut open, tail } => {
                    open.extend(tail);
                    let mut full = self.committed.clone();
                    full.extend(open);
                    snapshot(out, "partial", &render(&full))?;
                }
                Event::Eou { .. } => {}
            }
        }
        Ok(())
    }
}

pub fn run(model: &Path, vad: &Path, lang: &str, threads: usize) -> Result<(), String> {
    let mut models = Models::load_file(model, vad)?;
    models.set_threads(threads);
    let mut session = Session::new(&models, lang, Default::default())?;
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut projection = Projection::default();
    let mut frame = [0u8; FRAME_BYTES];
    let mut frames = 0;
    let err = |e: io::Error| e.to_string();
    writeln!(output, "ready").map_err(err)?;
    output.flush().map_err(err)?;
    while read_frame(&mut input, &mut frame).map_err(err)? {
        frames += 1;
        if frames > MAX_FRAMES { return Err("PCM duration limit".into()); }
        let samples: Vec<f32> = frame.chunks_exact(2)
            .map(|pair| i16::from_le_bytes([pair[0], pair[1]]) as f32 / 32768.0)
            .collect();
        projection.events(session.push(&samples), &mut output).map_err(err)?;
        writeln!(output, "ack\t{frames}").map_err(err)?;
        output.flush().map_err(err)?;
    }
    if frames == 0 { return Err("empty PCM session".into()); }
    projection.events(session.finish(), &mut output).map_err(err)?;
    snapshot(&mut output, "final", &render(&projection.committed)).map_err(err)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_fixed_frames_and_eof() {
        let mut frame = [0; FRAME_BYTES];
        assert!(!read_frame(&mut &[][..], &mut frame).unwrap());
        assert!(read_frame(&mut &[1; FRAME_BYTES][..], &mut frame).unwrap());
        assert_eq!(frame[0], 1);
        assert!(read_frame(&mut &[1; FRAME_BYTES - 1][..], &mut frame).is_err());
    }
    #[test]
    fn utf8_framing_has_no_control_injection() {
        let mut out = Vec::new();
        snapshot(&mut out, "partial", "я\t\n").unwrap();
        assert_eq!(out, b"partial\td18f090a\n");
    }
}
