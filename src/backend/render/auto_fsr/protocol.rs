// SPDX-License-Identifier: GPL-3.0-only
//! The messages between the compositor and `mesmerize-upscaler`, one per packet of a SOCK_SEQPACKET socket, host byte
//! order, file descriptors as SCM_RIGHTS. The other side is `auto-fsr/service/protocol.h`: change both together.

pub const VERSION: u32 = 1;
pub const INPUTS: usize = 2;
pub const OUTPUTS: usize = 4;
pub const MAX_MODIFIERS: usize = 32;

const SETUP: u32 = 1;
const READY: u32 = 2;
const FRAME: u32 = 3;
const QUEUED: u32 = 4;
const FAILED: u32 = 5;

fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_ne_bytes()).collect()
}

pub fn setup(source: (u32, u32), target: (u32, u32), pq: bool, modifiers: &[u64]) -> Vec<u8> {
    let count = modifiers.len().min(MAX_MODIFIERS);
    let mut data =
        bytes(&[SETUP, VERSION, source.0, source.1, target.0, target.1, u32::from(pq), count as u32]);
    for i in 0..MAX_MODIFIERS {
        data.extend(modifiers.get(i).copied().unwrap_or(0).to_ne_bytes());
    }
    data
}

pub fn frame(input: usize, output: usize, reset: bool, milliseconds: f32, sharpness: f32) -> Vec<u8> {
    let words = [FRAME, input as u32, output as u32, u32::from(reset), milliseconds.to_bits(), sharpness.to_bits()];
    bytes(&words)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plane {
    pub stride: u32,
    pub offset: u32,
    pub modifier: u64,
}

#[derive(Debug, PartialEq)]
pub enum Message {
    Ready { memory_mib: u32, planes: Vec<Plane> },
    Queued { input: usize, output: usize, gpu_ms: f32 },
    Failed(String),
}

/// `None` for anything that is not exactly a message.
pub fn read(data: &[u8]) -> Option<Message> {
    let word = |at: usize| data.get(at..at + 4).map(|b| u32::from_ne_bytes(b.try_into().unwrap()));
    match word(0)? {
        READY if data.len() == 8 + 16 * (INPUTS + OUTPUTS) => Some(Message::Ready {
            memory_mib: word(4)?,
            planes: (0..INPUTS + OUTPUTS)
                .map(|i| 8 + 16 * i)
                .map(|at| {
                    let modifier = u64::from_ne_bytes(data.get(at + 8..at + 16)?.try_into().unwrap());
                    Some(Plane { stride: word(at)?, offset: word(at + 4)?, modifier })
                })
                .collect::<Option<_>>()?,
        }),
        QUEUED if data.len() == 20 => {
            let (input, output) = (word(4)? as usize, word(8)? as usize);
            let gpu_ms = f32::from_bits(word(12)?);
            (input < INPUTS && output < OUTPUTS && gpu_ms.is_finite())
                .then_some(Message::Queued { input, output, gpu_ms })
        }
        FAILED if data.len() == 256 => {
            let text = data[4..].split(|b| *b == 0).next().unwrap_or_default();
            Some(Message::Failed(String::from_utf8_lossy(text).into_owned()))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_those_of_the_c_header() {
        assert_eq!(setup((1, 2), (3, 4), true, &[5; 40]).len(), 32 + 8 * MAX_MODIFIERS);
        assert_eq!(frame(1, 2, false, 8.3, 0.5).len(), 24);
    }

    #[test]
    fn nonsense_is_no_message() {
        assert_eq!(read(&[]), None);
        assert_eq!(read(&bytes(&[QUEUED, 0, 0])), None);
        assert_eq!(read(&bytes(&[QUEUED, 9, 0, 0, 0])), None, "an image that does not exist");
        assert_eq!(read(&bytes(&[QUEUED, 1, 3, f32::NAN.to_bits(), 0])), None);
        assert_eq!(read(&bytes(&[77, 1, 3, 0, 0])), None);
        assert_eq!(
            read(&bytes(&[QUEUED, 1, 3, 2.5f32.to_bits(), 0])),
            Some(Message::Queued { input: 1, output: 3, gpu_ms: 2.5 })
        );
        let mut failed = bytes(&[FAILED]);
        failed.extend(b"no GPU\0");
        failed.resize(256, 0);
        assert_eq!(read(&failed), Some(Message::Failed("no GPU".into())));
    }
}
