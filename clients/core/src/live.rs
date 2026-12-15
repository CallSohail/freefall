//! Bounded, dry-run Live sessions. Only the session thread owns the socket
//! and screen backend. The optional producer reads unframed PCM from a pipe.
use std::io::{self, IsTerminal, Read};
use std::sync::mpsc::{self, SyncSender, TryRecvError};
use std::time::{Duration, Instant};

use crate::protocol::{BrainEvent, Mode, ev};
use crate::runner::Args;
use crate::session::Client;
use crate::transport::Transport;
use serde_json::json;

const PERIOD: Duration = Duration::from_millis(20);
const BYTES: usize = 24000 * 2 / 50;

fn read_pcm(mut source: impl Read, tx: SyncSender<Result<Vec<u8>, String>>) {
    loop {
        let mut buf = vec![0; BYTES];
        let mut used = 0;
        while used < BYTES {
            match source.read(&mut buf[used..]) {
                Ok(0) => break,
                Ok(n) => used += n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => {
                    let _ = tx.send(Err(e.to_string()));
                    return;
                }
            }
        }
        if used == 0 {
            return;
        }
        if used & 1 != 0 {
            let _ = tx.send(Err("truncated PCM16 sample".into()));
            return;
        }
        buf.truncate(used);
        if tx.send(Ok(buf)).is_err() || used < BYTES {
            return;
        }
    }
}

pub(crate) fn run<T: Transport>(
    c: &mut Client<T>,
    args: &Args,
    provider: &str,
    output: &mut impl FnMut(String),
) -> Result<(), String> {
    if c.cfg.mode != Mode::DryRun || (args.pcm_stdin && io::stdin().is_terminal()) {
        return Err("Live requires dry-run and PCM input must be piped".into());
    }
    c.send(ev::LIVE_START, &json!({"provider":provider,"speak":false}))?;
    let result = stream(c, args, output);
    let stop = c.send(ev::LIVE_STOP, &json!({}));
    result.and(stop)
}

fn stream<T: Transport>(c: &mut Client<T>, args: &Args, output: &mut impl FnMut(String)) -> Result<(), String> {
    let handshake = Instant::now();
    loop {
        c.poll_user()?;
        if c.stopped() {
            return Ok(());
        }
        if handshake.elapsed() >= Duration::from_secs(15) {
            return Err("Live handshake timed out".into());
        }
        match c.pump(PERIOD)? {
            Some(BrainEvent::LiveState { on: true, .. }) => break,
            Some(BrainEvent::LiveState { on: false, error }) => return Err(error.unwrap_or("Live refused".into())),
            Some(BrainEvent::Error(e)) => return Err(e.message),
            _ => {}
        }
    }
    output("Live connected (dry-run)".into());
    let mut pcm = args.pcm_stdin.then(|| {
        let (tx, rx) = mpsc::sync_channel(3);
        std::thread::spawn(move || read_pcm(io::stdin().lock(), tx));
        rx
    });
    let started = Instant::now();
    let budget = Duration::from_secs(args.seconds);
    let mut frame_due = Duration::ZERO;
    let mut audio_due = Duration::ZERO;
    let mut frames = 0u64;
    let mut chunks = 0u32;
    while started.elapsed() < budget {
        c.poll_user()?;
        if c.stopped() {
            break;
        }
        if started.elapsed() >= frame_due {
            if !c.capture_once()? {
                return Err("Live capture unavailable or scope lost".into());
            }
            frames += 1;
            frame_due = started.elapsed() + args.refresh;
        }
        if let Some(rx) = pcm.as_ref().filter(|_| started.elapsed() >= audio_due) {
            match rx.try_recv() {
                Ok(bytes) => {
                    chunks = chunks.checked_add(1).ok_or("audio sequence exhausted")?;
                    c.send_audio(chunks, &bytes?)?;
                }
                Err(TryRecvError::Disconnected) => pcm = None,
                Err(TryRecvError::Empty) => {}
            }
            audio_due = started.elapsed() + PERIOD;
        }
        let mut due = frame_due.min(budget);
        if pcm.is_some() {
            due = due.min(audio_due);
        }
        let event = c.pump(due.saturating_sub(started.elapsed()).min(PERIOD))?;
        match event {
            Some(BrainEvent::LiveState { on: false, error }) => return Err(error.unwrap_or("Live disconnected".into())),
            Some(BrainEvent::LiveTranscript { role, text }) => output(format!("{role}: {text}")),
            Some(BrainEvent::Error(e)) => return Err(e.message),
            _ => {}
        }
        for r in c.results.drain(..) {
            output(format!("{} ok={} {}", r.cmd_id, r.ok, r.error.unwrap_or_default()));
        }
        for s in c.said.drain(..) {
            output(format!("say: {s}"));
        }
        c.labels.clear();
    }
    output(format!("Live sent {frames} frames and {chunks} audio chunks"));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pcm_preserves_short_tail_and_rejects_half_samples() {
        let (tx, rx) = mpsc::sync_channel(3);
        read_pcm(&vec![7; BYTES + 2][..], tx);
        assert_eq!(rx.recv().unwrap().unwrap(), vec![7; BYTES]);
        assert_eq!(rx.recv().unwrap().unwrap(), vec![7; 2]);
        assert!(rx.recv().is_err());
        let (tx, rx) = mpsc::sync_channel(1);
        read_pcm(&[1, 2, 3][..], tx);
        assert!(rx.recv().unwrap().is_err());
    }
    #[test]
    fn live_requires_explicit_dry_run_compatible_options() {
        for flags in [
            "--pcm-stdin",
            "--live-provider fake:fixture --mode background",
            "--live-provider fake:fixture --text hi",
            "--live-provider fake:fixture --seconds 0",
        ] {
            assert!(
                crate::runner::parse_args(&flags.split_whitespace().map(String::from).collect::<Vec<_>>()).is_err()
            );
        }
    }
}
