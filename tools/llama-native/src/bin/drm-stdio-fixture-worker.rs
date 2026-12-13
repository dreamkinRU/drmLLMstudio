//! CI-only DRMF stdio protocol worker; NO llama.cpp inference.
//! Used to distinguish production launcher transport from reference file IPC.
#![forbid(unsafe_code)]

use drm_llm::protocol::{
    read_frame, write_frame, Capability, Channel, Control, Frame, TerminalState, VERSION,
};
use std::io::{self, Write};

const EXPECTED_PROMPT: &str = "DRM protected transport smoke";
const EXPECTED_BUILD: &str = "drm-stdio-fixture-r1";
const RESPONSE: &str = "protected stdio fixture";
const MARKER: &[u8] = b"drm-stdio-test-v1";

fn run() -> Result<(), String> {
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    if cwd.file_name().and_then(|n| n.to_str()) != Some("rw") {
        return Err("invalid isolated working directory".into());
    }
    if std::fs::read(cwd.join("stdio-fixture.marker")).map_err(|e| e.to_string())? != MARKER {
        return Err("missing trusted fixture marker".into());
    }
    let model = cwd.parent().ok_or("missing stage")?.join("ro/model.gguf");
    if !model.is_file() || model.metadata().map_err(|e| e.to_string())?.len() == 0 {
        return Err("isolated model not present".into());
    }

    // Production launcher maps child stdin -> host control writer;
    // child stderr -> independent host control reader;
    // child stdout -> independent host text reader.
    let mut input = io::stdin().lock();
    let mut control = io::stderr().lock();
    let mut text = io::stdout().lock();
    match read_frame(&mut input, Channel::Control).map_err(|e| format!("hello: {e:?}"))? {
        Some(Frame::Control(Control::Hello { min_version, max_version }))
            if min_version <= VERSION && VERSION <= max_version => {}
        _ => return Err("invalid Hello".into()),
    }
    write_frame(&mut control, Channel::Control, &Frame::Control(Control::HelloAck {
        version: VERSION,
        build_id: EXPECTED_BUILD.to_owned(),
        capabilities: vec![Capability::Generate, Capability::Cancel],
    })).map_err(|e| format!("ack: {e:?}"))?;
    control.flush().map_err(|e| e.to_string())?;

    match read_frame(&mut input, Channel::Control).map_err(|e| format!("generate: {e:?}"))? {
        Some(Frame::Control(Control::Generate { generation_id: 1, prompt, max_new_tokens: 1 }))
            if prompt == EXPECTED_PROMPT => {}
        _ => return Err("unexpected or unadmitted Generate".into()),
    }
    write_frame(&mut text, Channel::Text, &Frame::Text {
        generation_id: 1,
        sequence: 1,
        text: RESPONSE.to_owned(),
    }).map_err(|e| format!("text: {e:?}"))?;
    text.flush().map_err(|e| e.to_string())?;
    write_frame(&mut control, Channel::Control, &Frame::Control(Control::Terminal {
        generation_id: 1,
        through_sequence: 1,
        state: TerminalState::Completed,
    })).map_err(|e| format!("terminal: {e:?}"))?;
    control.flush().map_err(|e| e.to_string())?;
    // Process exit supplies EOF on both independent pipes.
    Ok(())
}

fn main() {
    if std::env::args_os().count() != 1 {
        std::process::exit(2);
    }
    if let Err(e) = run() {
        eprintln!("stdio fixture failed: {e}");
        std::process::exit(1);
    }
}
