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
}
