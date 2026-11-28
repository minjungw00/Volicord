//! Length-checked canonical storage and portable bundle values.
use crate::{
    Error, ErrorKind, NonUserQuestionOutcome, QuestionAlternative, QuestionDependency,
    QuestionEstablishedFact, QuestionEvidenceFreshness, QuestionId, QuestionTerminalOutcome,
    SourceId,
};

pub(crate) fn encode_strings(values: &[String]) -> Vec<u8> {
    let mut bytes = Vec::new();
    push_u64(&mut bytes, values.len() as u64);
    for value in values {
        push_bytes(&mut bytes, value.as_bytes());
    }
    bytes
}

pub(crate) fn decode_strings(bytes: &[u8]) -> Result<Vec<String>, Error> {
    let mut cursor = BlobCursor::new(bytes);
    let count = cursor.count()?;
    let mut values = Vec::with_capacity(count);
    for _ in 0..count {
        let value = std::str::from_utf8(cursor.bytes()?).map_err(|_| malformed_blob())?;
        values.push(value.to_owned());
    }
    cursor.finish()?;
    Ok(values)
}

pub(crate) fn encode_source_ids(values: &[SourceId]) -> Vec<u8> {
    let mut bytes = Vec::new();
    push_u64(&mut bytes, values.len() as u64);
    for value in values {
        bytes.extend_from_slice(value.as_bytes());
    }
    bytes
}

pub(crate) fn decode_source_ids(bytes: &[u8]) -> Result<Vec<SourceId>, Error> {
    let mut cursor = BlobCursor::new(bytes);
    let count = cursor.count()?;
    if count > bytes.len().saturating_sub(cursor.offset) / 16 {
        return Err(malformed_blob());
    }
    let mut values = Vec::with_capacity(count);
    for _ in 0..count {
        values.push(SourceId::from_slice(cursor.fixed(16)?)?);
    }
    cursor.finish()?;
    Ok(values)
}

pub(crate) fn encode_dependencies(values: &[QuestionDependency]) -> Vec<u8> {
    let mut bytes = Vec::new();
    push_u64(&mut bytes, values.len() as u64);
    for value in values {
        bytes.extend_from_slice(value.question_id.as_bytes());
        push_u64(&mut bytes, value.required_revision);
        push_bytes(&mut bytes, value.required_outcome.as_str().as_bytes());
        push_bytes(&mut bytes, &encode_source_ids(&value.required_source_basis));
        push_bytes(
            &mut bytes,
            &encode_terminal_outcomes(&value.blocked_outcomes),
        );
        push_bytes(
            &mut bytes,
            &encode_terminal_outcomes(&value.superseding_outcomes),
        );
        push_bytes(
            &mut bytes,
            &encode_source_ids(&value.assessment_source_basis),
        );
    }
    bytes
}

pub(crate) fn decode_dependencies(bytes: &[u8]) -> Result<Vec<QuestionDependency>, Error> {
    let mut cursor = BlobCursor::new(bytes);
    let count = cursor.count()?;
    let mut values = Vec::with_capacity(count);
    for _ in 0..count {
        let question_id = QuestionId::from_slice(cursor.fixed(16)?)?;
        let required_revision = cursor.u64()?;
        let required_outcome = QuestionTerminalOutcome::parse(
            std::str::from_utf8(cursor.bytes()?).map_err(|_| malformed_blob())?,
        )
        .ok_or_else(malformed_blob)?;
        let required_source_basis = decode_source_ids(cursor.bytes()?)?;
        let blocked_outcomes = decode_terminal_outcomes(cursor.bytes()?)?;
        let superseding_outcomes = decode_terminal_outcomes(cursor.bytes()?)?;
        let assessment_source_basis = decode_source_ids(cursor.bytes()?)?;
        values.push(QuestionDependency {
            question_id,
            required_revision,
            required_outcome,
            required_source_basis,
            blocked_outcomes,
            superseding_outcomes,
            assessment_source_basis,
        });
    }
    cursor.finish()?;
    Ok(values)
}

pub(crate) fn encode_terminal_outcomes(values: &[QuestionTerminalOutcome]) -> Vec<u8> {
    encode_strings(
        &values
            .iter()
            .map(|value| value.as_str().to_owned())
            .collect::<Vec<_>>(),
    )
}

pub(crate) fn decode_terminal_outcomes(
    bytes: &[u8],
) -> Result<Vec<QuestionTerminalOutcome>, Error> {
    decode_strings(bytes)?
        .into_iter()
        .map(|value| QuestionTerminalOutcome::parse(&value).ok_or_else(malformed_blob))
        .collect()
}

pub(crate) fn encode_non_user_outcomes(values: &[NonUserQuestionOutcome]) -> Vec<u8> {
    encode_strings(
        &values
            .iter()
            .map(|value| value.as_str().to_owned())
            .collect::<Vec<_>>(),
    )
}

pub(crate) fn decode_non_user_outcomes(bytes: &[u8]) -> Result<Vec<NonUserQuestionOutcome>, Error> {
    decode_strings(bytes)?
        .into_iter()
        .map(|value| NonUserQuestionOutcome::parse(&value).ok_or_else(malformed_blob))
        .collect()
}

pub(crate) fn encode_established_facts(values: &[QuestionEstablishedFact]) -> Vec<u8> {
    let mut bytes = Vec::new();
    push_u64(&mut bytes, values.len() as u64);
    for value in values {
        push_bytes(&mut bytes, value.statement.as_bytes());
        push_bytes(&mut bytes, &encode_source_ids(&value.source_basis));
        match &value.capability {
            Some(capability) => {
                bytes.push(1);
                push_bytes(&mut bytes, capability.as_bytes());
            }
            None => bytes.push(0),
        }
        push_bytes(&mut bytes, value.freshness.as_str().as_bytes());
    }
    bytes
}

pub(crate) fn decode_established_facts(
    bytes: &[u8],
) -> Result<Vec<QuestionEstablishedFact>, Error> {
    let mut cursor = BlobCursor::new(bytes);
    let count = cursor.count()?;
    let mut values = Vec::with_capacity(count);
    for _ in 0..count {
        let statement = std::str::from_utf8(cursor.bytes()?)
            .map_err(|_| malformed_blob())?
            .to_owned();
        let source_basis = decode_source_ids(cursor.bytes()?)?;
        let capability = match cursor.byte()? {
            0 => None,
            1 => Some(
                std::str::from_utf8(cursor.bytes()?)
                    .map_err(|_| malformed_blob())?
                    .to_owned(),
            ),
            _ => return Err(malformed_blob()),
        };
        let freshness = QuestionEvidenceFreshness::parse(
            std::str::from_utf8(cursor.bytes()?).map_err(|_| malformed_blob())?,
        )
        .ok_or_else(malformed_blob)?;
        values.push(QuestionEstablishedFact {
            statement,
            source_basis,
            capability,
            freshness,
        });
    }
    cursor.finish()?;
    Ok(values)
}

pub(crate) fn encode_alternatives(values: &[QuestionAlternative]) -> Vec<u8> {
    let mut bytes = Vec::new();
    push_u64(&mut bytes, values.len() as u64);
    for value in values {
        push_bytes(&mut bytes, value.key.as_bytes());
        push_bytes(&mut bytes, value.label.as_bytes());
        push_bytes(&mut bytes, value.consequence.as_bytes());
    }
    bytes
}

pub(crate) fn decode_alternatives(bytes: &[u8]) -> Result<Vec<QuestionAlternative>, Error> {
    let mut cursor = BlobCursor::new(bytes);
    let count = cursor.count()?;
    let mut values = Vec::with_capacity(count);
    for _ in 0..count {
        let key = std::str::from_utf8(cursor.bytes()?)
            .map_err(|_| malformed_blob())?
            .to_owned();
        let label = std::str::from_utf8(cursor.bytes()?)
            .map_err(|_| malformed_blob())?
            .to_owned();
        let consequence = std::str::from_utf8(cursor.bytes()?)
            .map_err(|_| malformed_blob())?
            .to_owned();
        values.push(QuestionAlternative {
            key,
            label,
            consequence,
        });
    }
    cursor.finish()?;
    Ok(values)
}

fn push_u64(bytes: &mut Vec<u8>, value: u64) {
    bytes.extend_from_slice(&value.to_be_bytes());
}

fn push_bytes(bytes: &mut Vec<u8>, value: &[u8]) {
    push_u64(bytes, value.len() as u64);
    bytes.extend_from_slice(value);
}

struct BlobCursor<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl<'a> BlobCursor<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, offset: 0 }
    }

    fn count(&mut self) -> Result<usize, Error> {
        let count = usize::try_from(self.u64()?).map_err(|_| malformed_blob())?;
        // Every encoded element occupies at least one byte. Validate before
        // any decoder reserves from an untrusted durable length/count header.
        if count > self.bytes.len().saturating_sub(self.offset) {
            return Err(malformed_blob());
        }
        Ok(count)
    }

    fn u64(&mut self) -> Result<u64, Error> {
        let bytes: [u8; 8] = self.fixed(8)?.try_into().map_err(|_| malformed_blob())?;
        Ok(u64::from_be_bytes(bytes))
    }

    fn byte(&mut self) -> Result<u8, Error> {
        Ok(self.fixed(1)?[0])
    }

    fn bytes(&mut self) -> Result<&'a [u8], Error> {
        let length = self.count()?;
        self.fixed(length)
    }

    fn fixed(&mut self, length: usize) -> Result<&'a [u8], Error> {
        let end = self.offset.checked_add(length).ok_or_else(malformed_blob)?;
        let value = self
            .bytes
            .get(self.offset..end)
            .ok_or_else(malformed_blob)?;
        self.offset = end;
        Ok(value)
    }

    fn finish(self) -> Result<(), Error> {
        if self.offset != self.bytes.len() {
            return Err(malformed_blob());
        }
        Ok(())
    }
}

fn malformed_blob() -> Error {
    Error::new(
        ErrorKind::CorruptState,
        "stored canonical structured value is malformed",
    )
}
