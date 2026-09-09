use serde::{Deserialize, Serialize};
use std::io::{self, Write};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checkpoint {
    pub tick: usize,
    pub digest: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReplayTape<I, M> {
    pub metadata: M,
    pub frames: Vec<I>,
    pub checkpoints: Vec<Checkpoint>,
}
impl<I, M> ReplayTape<I, M> {
    pub fn new(metadata: M) -> Self {
        Self {
            metadata,
            frames: Vec::new(),
            checkpoints: Vec::new(),
        }
    }
    pub fn record(&mut self, input: I, limit: usize) -> Result<(), &'static str> {
        if self.frames.len() >= limit {
            return Err("recording frame limit reached");
        }
        self.frames.push(input);
        Ok(())
    }
    pub fn validate_checkpoints(&self) -> Result<(), &'static str> {
        let mut previous = 0;
        for point in &self.checkpoints {
            if point.tick == 0
                || point.tick <= previous
                || point.tick > self.frames.len()
                || point.digest.len() != 64
                || !point.digest.bytes().all(|b| b.is_ascii_hexdigit())
            {
                return Err("invalid replay checkpoint");
            }
            previous = point.tick;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckpointAction {
    None,
    Record,
    Verify(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayStep {
    pub tick: usize,
    pub checkpoint: CheckpointAction,
    pub finished: bool,
}

/// Runtime cursor shared by recording and playback. Snapshot capture, persistence
/// and host state transitions remain caller-owned.
#[derive(Debug, Clone)]
pub struct ReplayCursor {
    tick: usize,
    choice: usize,
    checkpoint_interval: usize,
}
impl Default for ReplayCursor {
    fn default() -> Self {
        Self::new(60).expect("nonzero checkpoint interval")
    }
}
impl ReplayCursor {
    pub fn new(checkpoint_interval: usize) -> Result<Self, &'static str> {
        if checkpoint_interval == 0 {
            return Err("checkpoint interval must be positive");
        }
        Ok(Self {
            tick: 0,
            choice: 0,
            checkpoint_interval,
        })
    }
    pub fn reset(&mut self) {
        self.tick = 0;
        self.choice = 0;
    }
    pub fn tick(&self) -> usize {
        self.tick
    }
    pub fn playback_frame<'a, I, M>(&self, tape: &'a ReplayTape<I, M>) -> Option<&'a I> {
        tape.frames.get(self.tick)
    }
    pub fn expected_choice<'a, T>(&self, choices: &'a [(usize, T)]) -> Result<&'a T, &'static str> {
        let Some((tick, choice)) = choices.get(self.choice) else {
            return Err("replay ended before a choice");
        };
        if *tick != self.tick {
            return Err("replay choice tick mismatch");
        }
        Ok(choice)
    }
    pub fn accept_choice(&mut self) -> Result<(), &'static str> {
        self.choice = self
            .choice
            .checked_add(1)
            .ok_or("replay choice cursor exhausted")?;
        Ok(())
    }
    pub fn advance(
        &mut self,
        playback: Option<(usize, &[Checkpoint])>,
        recording: bool,
    ) -> Result<ReplayStep, &'static str> {
        self.tick = self.tick.checked_add(1).ok_or("replay tick exhausted")?;
        let expected = playback.and_then(|(_, checkpoints)| {
            checkpoints
                .binary_search_by_key(&self.tick, |checkpoint| checkpoint.tick)
                .ok()
                .map(|index| checkpoints[index].digest.clone())
        });
        let checkpoint = if let Some(expected) = expected {
            CheckpointAction::Verify(expected)
        } else if recording && self.tick.is_multiple_of(self.checkpoint_interval) {
            CheckpointAction::Record
        } else {
            CheckpointAction::None
        };
        Ok(ReplayStep {
            tick: self.tick,
            checkpoint,
            finished: playback.is_some_and(|(frames, _)| self.tick >= frames),
        })
    }
    pub fn needs_final_checkpoint(&self, checkpoints: &[Checkpoint]) -> bool {
        self.tick > 0
            && checkpoints
                .last()
                .is_none_or(|checkpoint| checkpoint.tick != self.tick)
    }
}
/// Stable serialized content hash; the host owns canonical ordering and version compatibility.
pub fn checksum(value: &impl Serialize) -> Result<String, serde_json::Error> {
    let mut writer = HashWriter {
        hash: blake3::Hasher::new(),
        buffer: [0; 4096],
        used: 0,
    };
    serde_json::to_writer(&mut writer, value)?;
    writer.flush_buffer();
    Ok(writer.hash.finalize().to_hex().to_string())
}
struct HashWriter {
    hash: blake3::Hasher,
    buffer: [u8; 4096],
    used: usize,
}
impl HashWriter {
    fn flush_buffer(&mut self) {
        self.hash.update(&self.buffer[..self.used]);
        self.used = 0;
    }
}
impl Write for HashWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        // JSON emits many tiny writes; batch them without allocating a serialized document.
        if self.used + bytes.len() > self.buffer.len() {
            self.flush_buffer();
        }
        if bytes.len() >= self.buffer.len() {
            self.hash.update(bytes);
        } else {
            self.buffer[self.used..self.used + bytes.len()].copy_from_slice(bytes);
            self.used += bytes.len();
        }
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        self.flush_buffer();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn streaming_hash_matches_serialized_bytes() {
        let data = (
            vec![(1, [1.25_f32, -0.0]), (2, [9.0, 2.0])],
            "escaped\ntext",
            Some(3),
        );
        assert_eq!(
            checksum(&data).unwrap(),
            blake3::hash(&serde_json::to_vec(&data).unwrap())
                .to_hex()
                .to_string()
        );
        let large = vec!["multiple buffered chunks"; 2000];
        assert_eq!(
            checksum(&large).unwrap(),
            blake3::hash(&serde_json::to_vec(&large).unwrap())
                .to_hex()
                .to_string()
        );
    }
    #[test]
    fn tape_limits_and_checkpoint_order_are_validated() {
        let mut tape = ReplayTape::new(());
        tape.record(1, 1).unwrap();
        assert!(tape.record(2, 1).is_err());
        tape.checkpoints.push(Checkpoint {
            tick: 1,
            digest: checksum(&1).unwrap(),
        });
        assert!(tape.validate_checkpoints().is_ok());
        tape.checkpoints.push(tape.checkpoints[0].clone());
        assert!(tape.validate_checkpoints().is_err());
    }

    #[test]
    fn cursor_drives_frames_choices_and_checkpoints() {
        let mut tape = ReplayTape::new(());
        tape.frames = vec![10, 20, 30];
        tape.checkpoints.push(Checkpoint {
            tick: 2,
            digest: "a".repeat(64),
        });
        let choices = [(1, "upgrade")];
        let mut cursor = ReplayCursor::new(2).unwrap();
        assert_eq!(cursor.playback_frame(&tape), Some(&10));
        let step = cursor
            .advance(Some((tape.frames.len(), &tape.checkpoints)), false)
            .unwrap();
        assert_eq!(step.checkpoint, CheckpointAction::None);
        assert_eq!(cursor.expected_choice(&choices).unwrap(), &"upgrade");
        cursor.accept_choice().unwrap();
        let step = cursor
            .advance(Some((tape.frames.len(), &tape.checkpoints)), false)
            .unwrap();
        assert_eq!(step.checkpoint, CheckpointAction::Verify("a".repeat(64)));
        assert!(!step.finished);
        let step = cursor
            .advance(Some((tape.frames.len(), &tape.checkpoints)), false)
            .unwrap();
        assert!(step.finished);
        assert!(cursor.needs_final_checkpoint(&tape.checkpoints));
    }
}
