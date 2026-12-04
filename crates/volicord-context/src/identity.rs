use crate::{Error, ErrorKind};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fmt;

/// Decode the exact hexadecimal wire spelling of an opaque identity.
pub fn decode_hex_identity<const N: usize>(value: &str) -> Result<[u8; N], Error> {
    if value.len() != N * 2 {
        return Err(Error::new(
            ErrorKind::InvalidInput,
            format!("identity must contain {} hexadecimal digits", N * 2),
        ));
    }
    let mut decoded = [0; N];
    for (byte, pair) in decoded.iter_mut().zip(value.as_bytes().chunks_exact(2)) {
        *byte = (hex_digit(pair[0])? << 4) | hex_digit(pair[1])?;
    }
    Ok(decoded)
}

fn hex_digit(value: u8) -> Result<u8, Error> {
    match value {
        b'0'..=b'9' => Ok(value - b'0'),
        b'a'..=b'f' => Ok(value - b'a' + 10),
        b'A'..=b'F' => Ok(value - b'A' + 10),
        _ => Err(Error::new(
            ErrorKind::InvalidInput,
            "identity contains a non-hexadecimal digit",
        )),
    }
}

macro_rules! opaque_id {
    ($name:ident) => {
        #[derive(Clone, Copy, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
        pub struct $name([u8; 16]);

        impl $name {
            pub const fn from_bytes(bytes: [u8; 16]) -> Self {
                Self(bytes)
            }

            pub const fn as_bytes(&self) -> &[u8; 16] {
                &self.0
            }

            pub fn from_slice(bytes: &[u8]) -> Result<Self, Error> {
                let value: [u8; 16] = bytes.try_into().map_err(|_| {
                    Error::new(ErrorKind::CorruptState, "stored identity is not 128 bits")
                })?;
                Ok(Self(value))
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Display::fmt(self, formatter)
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                const HEX: &[u8; 16] = b"0123456789abcdef";
                let mut encoded = [0_u8; 32];
                for (byte, pair) in self.0.iter().zip(encoded.chunks_exact_mut(2)) {
                    pair[0] = HEX[usize::from(byte >> 4)];
                    pair[1] = HEX[usize::from(byte & 15)];
                }
                // One formatting write for the same ASCII identity, including
                // Debug/evidence digests over complete canonical histories.
                formatter.write_str(std::str::from_utf8(&encoded).map_err(|_| fmt::Error)?)
            }
        }
    };
}

opaque_id!(ProjectId);
opaque_id!(SourceId);
opaque_id!(OperationId);
opaque_id!(LocalBindingId);
opaque_id!(QuestionId);
opaque_id!(DecisionId);
opaque_id!(ContextItemId);
opaque_id!(CheckpointId);

/// Generates opaque 128-bit identity material.
pub trait IdGenerator: Send {
    fn next_id(&mut self) -> Result<[u8; 16], Error>;
}

#[derive(Debug, Default)]
pub struct SystemIdGenerator;

impl IdGenerator for SystemIdGenerator {
    fn next_id(&mut self) -> Result<[u8; 16], Error> {
        let mut bytes = [0_u8; 16];
        getrandom::fill(&mut bytes).map_err(|error| {
            Error::with_source(
                ErrorKind::StorageUnavailable,
                "operating-system randomness is unavailable",
                error,
            )
        })?;
        Ok(bytes)
    }
}

/// A finite deterministic sequence intended for tests and controlled fixtures.
#[derive(Debug)]
pub struct DeterministicIdGenerator {
    values: VecDeque<[u8; 16]>,
}

impl DeterministicIdGenerator {
    pub fn new(values: impl IntoIterator<Item = [u8; 16]>) -> Self {
        Self {
            values: values.into_iter().collect(),
        }
    }
}

impl IdGenerator for DeterministicIdGenerator {
    fn next_id(&mut self) -> Result<[u8; 16], Error> {
        self.values.pop_front().ok_or_else(|| {
            Error::new(
                ErrorKind::InvalidInput,
                "deterministic identity sequence is exhausted",
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{
        CheckpointId, ContextItemId, DecisionId, DeterministicIdGenerator, IdGenerator,
        OperationId, ProjectId, QuestionId, SourceId,
    };
    use std::any::TypeId;

    #[test]
    fn identifiers_are_distinct_types() {
        assert_ne!(TypeId::of::<ProjectId>(), TypeId::of::<SourceId>());
        assert_ne!(TypeId::of::<ProjectId>(), TypeId::of::<OperationId>());
        assert_ne!(TypeId::of::<SourceId>(), TypeId::of::<OperationId>());
        assert_ne!(TypeId::of::<QuestionId>(), TypeId::of::<DecisionId>());
        assert_ne!(TypeId::of::<ContextItemId>(), TypeId::of::<CheckpointId>());
    }

    #[test]
    fn deterministic_generator_returns_the_supplied_sequence() -> Result<(), crate::Error> {
        let mut generator = DeterministicIdGenerator::new([[7; 16], [9; 16]]);
        assert_eq!(generator.next_id()?, [7; 16]);
        assert_eq!(generator.next_id()?, [9; 16]);
        Ok(())
    }
}

#[cfg(test)]
mod formatting_tests {
    use super::*;
    use std::fmt::Write as _;

    #[test]
    fn identity_formatting_preserves_all_bytes_and_debug_representation() {
        for value in 0..=u8::MAX {
            let bytes = std::array::from_fn(|i| value.wrapping_add(i as u8));
            let mut expected = String::with_capacity(bytes.len() * 2);
            for byte in bytes {
                write!(expected, "{byte:02x}").expect("writing to a String");
            }
            assert_eq!(ProjectId::from_bytes(bytes).to_string(), expected);
            assert_eq!(format!("{:?}", SourceId::from_bytes(bytes)), expected);
        }
    }
}

#[cfg(test)]
mod hex_tests {
    use super::decode_hex_identity;

    #[test]
    fn accepts_exact_ascii_hex_digits_only() {
        assert_eq!(decode_hex_identity::<2>("0aF1").ok(), Some([10, 241]));
        for spelling in ["+af1", "-0f1", " af1", "é12", "0aF", "0aF11"] {
            assert!(decode_hex_identity::<2>(spelling).is_err(), "{spelling}");
        }
    }
}
