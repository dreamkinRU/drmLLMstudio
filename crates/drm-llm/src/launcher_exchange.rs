//! Host-side single-generation exchange. Transport implementations must
//! enforce the supplied deadline on every operation, including EOF.
use crate::protocol::{Channel, Control, Frame, GenerationGate, TerminalState};
use std::time::Instant;

#[cfg(windows)]
fn trace_host_acceptance(stage: &str) {
    use std::io::Write as _;
    if let Some(path) = std::env::var_os("DRM_LOCAL_ACCEPT_REPORT") {
        if let Ok(mut report) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
        {
            let _ = writeln!(report, "host.stage={stage}");
        }
    }
}

pub trait DeadlineTransport {
    fn send(&mut self, frame: Frame, deadline: Instant) -> Result<(), String>;
    fn receive(&mut self, channel: Channel, deadline: Instant) -> Result<Option<Frame>, String>;
    fn close_input(&mut self) -> Result<(), String>;
}

pub fn exchange(
    transport: &mut impl DeadlineTransport,
    build: &str,
    prompt: &str,
    generation: u64,
    tokens: u32,
    deadline: Instant,
    cancelled: impl Fn() -> bool,
) -> Result<String, String> {
    exchange_with_delta(
        transport,
        build,
        prompt,
        generation,
        tokens,
        deadline,
        cancelled,
        |_| Ok(()),
    )
}

#[allow(clippy::too_many_arguments)]
pub fn exchange_with_delta(
    transport: &mut impl DeadlineTransport,
    build: &str,
    prompt: &str,
    generation: u64,
    tokens: u32,
    deadline: Instant,
    cancelled: impl Fn() -> bool,
    mut on_delta: impl FnMut(&str) -> Result<(), String>,
) -> Result<String, String> {
    let err = |e| format!("{e:?}");
    let mut gate = GenerationGate::new(build.into(), prompt.into(), generation).map_err(err)?;
    let check = || {
        if cancelled() || Instant::now() >= deadline {
            Err("exchange cancelled or expired".to_owned())
        } else {
            Ok(())
        }
    };
    check()?;
    #[cfg(windows)]
    trace_host_acceptance("before_hello");
    transport.send(Frame::Control(gate.hello()), deadline)?;
    #[cfg(windows)]
    trace_host_acceptance("hello_sent");
    let Some(Frame::Control(ack)) = transport.receive(Channel::Control, deadline)? else {
        return Err("missing HelloAck".into());
    };
    gate.accept_ack(&ack).map_err(err)?;
    #[cfg(windows)]
    trace_host_acceptance("hello_ack_received");
    if let Err(e) = check() {
        gate.cancel();
        return Err(e);
    }
    let generate = gate.generate(prompt, tokens).map_err(err)?;
    transport.send(Frame::Control(generate), deadline)?;
    #[cfg(windows)]
    trace_host_acceptance("generate_sent");
    // The native worker closes its cancellation reader after terminal.
    // Read text until EOF independently of the terminal watermark.
    let mut output = String::new();
    let mut sequence = 0u64;
    loop {
        check()?;
        match transport.receive(Channel::Text, deadline)? {
            Some(Frame::Text {
                generation_id,
                sequence: next,
                text,
            }) if generation_id == generation && sequence.checked_add(1) == Some(next) => {
                sequence = next;
                if sequence > 4096 || output.len().saturating_add(text.len()) > 1024 * 1024 {
                    return Err("output limit exceeded".into());
                }
                on_delta(&text)?;
                output.push_str(&text);
            }
            None => break,
            _ => return Err("invalid text sequence".into()),
        }
    }
    check()?;
    match transport.receive(Channel::Control, deadline)? {
        Some(Frame::Control(Control::Terminal {
            generation_id,
            through_sequence,
            state: TerminalState::Completed,
        })) if generation_id == generation && through_sequence == sequence => {}
        _ => return Err("invalid terminal".into()),
    }
    transport.close_input()?;
    if transport.receive(Channel::Control, deadline)?.is_some() {
        return Err("unexpected trailing control".into());
    }
    check()?;
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{Capability, VERSION};
    use std::{collections::VecDeque, time::Duration};
    #[derive(Default)]
    struct Mock {
        sent: Vec<Frame>,
        control: VecDeque<Frame>,
        text: VecDeque<Frame>,
    }
    impl DeadlineTransport for Mock {
        fn send(&mut self, f: Frame, _: Instant) -> Result<(), String> {
            self.sent.push(f);
            Ok(())
        }
        fn receive(&mut self, c: Channel, _: Instant) -> Result<Option<Frame>, String> {
            Ok(match c {
                Channel::Control => self.control.pop_front(),
                Channel::Text => self.text.pop_front(),
            })
        }
        fn close_input(&mut self) -> Result<(), String> {
            Ok(())
        }
    }
    fn ack() -> Frame {
        Frame::Control(Control::HelloAck {
            version: VERSION,
            build_id: "trusted".into(),
            capabilities: vec![Capability::Generate, Capability::Cancel],
        })
    }
    #[test]
    fn rejects_missing_ack_without_generate() {
        let mut m = Mock::default();
        assert!(exchange(
            &mut m,
            "trusted",
            "prompt",
            1,
            8,
            Instant::now() + Duration::from_secs(1),
            || false
        )
        .is_err());
        assert_eq!(m.sent.len(), 1);
    }
    #[test]
    fn validates_terminal_and_text() {
        let mut m = Mock::default();
        m.control.push_back(ack());
        m.control.push_back(Frame::Control(Control::Terminal {
            generation_id: 1,
            through_sequence: 1,
            state: TerminalState::Completed,
        }));
        m.text.push_back(Frame::Text {
            generation_id: 1,
            sequence: 1,
            text: "answer".into(),
        });
        assert_eq!(
            exchange(
                &mut m,
                "trusted",
                "prompt",
                1,
                8,
                Instant::now() + Duration::from_secs(1),
                || false
            )
            .unwrap(),
            "answer"
        );
        assert!(matches!(
            m.sent[1],
            Frame::Control(Control::Generate { .. })
        ));
    }
    #[test]
    fn text_sequence_overflow_fails_closed_without_panic() {
        let mut m = Mock::default();
        m.control.push_back(ack());
        m.text.push_back(Frame::Text {
            generation_id: 1,
            sequence: 1,
            text: "prefix".into(),
        });
        // A forged maximum sequence must be rejected, never wrapped.
        m.text.push_back(Frame::Text {
            generation_id: 1,
            sequence: u64::MAX,
            text: "invalid".into(),
        });
        assert_eq!(
            exchange(
                &mut m,
                "trusted",
                "prompt",
                1,
                8,
                Instant::now() + Duration::from_secs(1),
                || false,
            ),
            Err("invalid text sequence".into())
        );
    }

    #[test]
    fn cancellation_before_hello() {
        let mut m = Mock::default();
        assert!(exchange(
            &mut m,
            "trusted",
            "prompt",
            1,
            8,
            Instant::now() + Duration::from_secs(1),
            || true
        )
        .is_err());
        assert!(m.sent.is_empty());
    }
}
