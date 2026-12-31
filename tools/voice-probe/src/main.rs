mod wav;
mod stream;

use std::path::Path;
use std::time::Instant;
use tinyasr::{Event, Models, Session, Word};

fn render(words: &[Word]) -> String {
    let mut text = String::new();
    for word in words {
        if !text.is_empty() && !word.join {
            text.push(' ');
        }
        text.push_str(&word.text);
    }
    text
}

#[derive(Default)]
struct Transcript {
    committed: Vec<Word>,
    first_partial_ms: Option<u128>,
}

impl Transcript {
    fn apply(&mut self, events: Vec<Event>, start: Instant) {
        for event in events {
            match event {
                Event::Commit(words) => self.committed.extend(words),
                Event::Replace(words) => self.committed = words,
                Event::Partial { mut open, tail } => {
                    open.extend(tail);
                    if !open.is_empty() {
                        self.first_partial_ms
                            .get_or_insert_with(|| start.elapsed().as_millis());
                        eprintln!("partial: {}", render(&open));
                    }
                }
                Event::Eou { .. } => {}
            }
        }
    }
}

fn run() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 5 {
        return Err("usage: drm-voice-probe <model.tzf> <silero_vad.onnx> <lang> <input.wav|--stream> <threads 1..8>".into());
    }
    let lang = args[2].to_str().ok_or("language must be UTF-8")?;
    let threads: usize = args[4]
        .to_str()
        .ok_or("invalid thread count")?
        .parse()
        .map_err(|_| "invalid thread count")?;
    if !(1..=8).contains(&threads) {
        return Err("thread count must be 1..8".into());
    }
    if !matches!(lang, "ru" | "en") {
        return Err("only ru/en are supported by this probe".into());
    }
    if args[3].to_str() == Some("--stream") {
        return stream::run(Path::new(&args[0]), Path::new(&args[1]), lang, threads);
    }
    let pcm = wav::read(Path::new(&args[3]))?;
    let load_start = Instant::now();
    let mut models = Models::load_file(Path::new(&args[0]), Path::new(&args[1]))?;
    models.set_threads(threads);
    let load_ms = load_start.elapsed().as_millis();
    let mut session = Session::new(&models, lang, Default::default())?;
    let duration = pcm.len() as f64 / f64::from(tinyasr::SAMPLE_RATE);
    let start = Instant::now();
    let mut transcript = Transcript::default();
    // Simulate incremental input without sleeping; this is offline throughput,
    // not microphone or real-time end-to-end latency.
    let chunk = tinyasr::SAMPLE_RATE as usize / 50;
    for samples in pcm.chunks(chunk) {
        transcript.apply(session.push(samples), start);
    }
    let finish_start = Instant::now();
    transcript.apply(session.finish(), start);
    let finish_ms = finish_start.elapsed().as_millis();
    let compute_s = start.elapsed().as_secs_f64();
    println!("{}", render(&transcript.committed));
    eprintln!(
        "engine=tinyasr api={} language={} threads={} audio_s={duration:.3} model_load_ms={load_ms} first_partial_compute_ms={} finish_compute_ms={finish_ms} compute_s={compute_s:.3} rtf={:.4}",
        tinyasr::version(),
        session.lang(),
        threads,
        transcript.first_partial_ms.map_or("none".into(), |n| n.to_string()),
        compute_s / duration,
    );
    Ok(())
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("voice probe: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str, join: bool) -> Word {
        Word {
            text: text.into(),
            start: 0.0,
            end: 0.1,
            join,
        }
    }

    #[test]
    fn commit_append_replace_and_join() {
        let mut output = Transcript::default();
        let start = Instant::now();
        output.apply(vec![Event::Commit(vec![word("Привет", false)])], start);
        output.apply(vec![Event::Commit(vec![word(",", true), word("мир", false)])], start);
        assert_eq!(render(&output.committed), "Привет, мир");
        output.apply(vec![Event::Replace(vec![word("Готово.", false)])], start);
        assert_eq!(render(&output.committed), "Готово.");
    }
}
