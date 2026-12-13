//! Experimental canonical binary framing, not an authenticated receipt.
//! The caller supplies an independently verified executable/build identity.
use crate::choice::{ChoiceId, MAX_ENABLED};
use crate::Event;

const MAGIC: &[u8; 5] = b"ATRP\x01";
pub const MAX_BYTES: usize = 1 << 20;
pub const MAX_STEPS: usize = 4096;
pub const MAX_EVENTS: usize = 4096;
pub const MAX_FIELD: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Terminal {
    Pass,
    Fail,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Step<'a> {
    pub time: u64,
    pub enabled: Vec<ChoiceId>,
    pub selected: ChoiceId,
    pub events: Vec<Event<'a>>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Artifact<'a> {
    pub build: [u8; 32],
    pub terminal: Terminal,
    pub steps: Vec<Step<'a>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Budget,
    Invalid,
    Identity,
    Truncated,
    Trailing,
}

fn put(out: &mut Vec<u8>, bytes: &[u8]) -> Result<(), Error> {
    if bytes.len() > MAX_BYTES - out.len() {
        return Err(Error::Budget);
    }
    out.extend_from_slice(bytes);
    Ok(())
}

fn number(out: &mut Vec<u8>, value: usize, max: usize) -> Result<(), Error> {
    if value > max {
        return Err(Error::Budget);
    }
    put(out, &(value as u32).to_be_bytes())
}

fn id(out: &mut Vec<u8>, value: ChoiceId) -> Result<(), Error> {
    for part in [value.actor, value.generation, value.operation] {
        put(out, &part.to_be_bytes())?;
    }
    Ok(())
}

fn valid_choices(enabled: &[ChoiceId], selected: ChoiceId) -> bool {
    !enabled.is_empty()
        && enabled.len() <= MAX_ENABLED
        && enabled.windows(2).all(|pair| pair[0] < pair[1])
        && enabled.binary_search(&selected).is_ok()
}

fn valid_field(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_FIELD
        && value.bytes().all(|byte| (32..=126).contains(&byte))
}

pub fn encode(artifact: &Artifact<'_>) -> Result<Vec<u8>, Error> {
    let mut out = Vec::new();
    put(&mut out, MAGIC)?;
    put(&mut out, &artifact.build)?;
    put(&mut out, &[if artifact.terminal == Terminal::Pass { 0 } else { 1 }])?;
    number(&mut out, artifact.steps.len(), MAX_STEPS)?;
    let mut last = None;
    for step in &artifact.steps {
        if last.is_some_and(|time| step.time < time) || !valid_choices(&step.enabled, step.selected) {
            return Err(Error::Invalid);
        }
        last = Some(step.time);
        put(&mut out, &step.time.to_be_bytes())?;
        number(&mut out, step.enabled.len(), MAX_ENABLED)?;
        for choice in &step.enabled {
            id(&mut out, *choice)?;
        }
        id(&mut out, step.selected)?;
        number(&mut out, step.events.len(), MAX_EVENTS)?;
        for event in &step.events {
            for field in [event.actor, event.kind, event.value] {
                if !valid_field(field) {
                    return Err(Error::Invalid);
                }
                number(&mut out, field.len(), MAX_FIELD)?;
                put(&mut out, field.as_bytes())?;
            }
        }
    }
    Ok(out)
}

struct Reader<'a> {
    rest: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], Error> {
        if count > self.rest.len() {
            return Err(Error::Truncated);
        }
        let (value, rest) = self.rest.split_at(count);
        self.rest = rest;
        Ok(value)
    }

    fn count(&mut self, max: usize) -> Result<usize, Error> {
        let bytes = self.take(4)?;
        let value = u32::from_be_bytes(bytes.try_into().map_err(|_| Error::Invalid)?) as usize;
        if value > max {
            return Err(Error::Budget);
        }
        Ok(value)
    }

    fn u64(&mut self) -> Result<u64, Error> {
        Ok(u64::from_be_bytes(
            self.take(8)?.try_into().map_err(|_| Error::Invalid)?,
        ))
    }

    fn id(&mut self) -> Result<ChoiceId, Error> {
        Ok(ChoiceId {
            actor: self.u64()?,
            generation: self.u64()?,
            operation: self.u64()?,
        })
    }

    fn field(&mut self) -> Result<&'a str, Error> {
        let count = self.count(MAX_FIELD)?;
        let value = std::str::from_utf8(self.take(count)?).map_err(|_| Error::Invalid)?;
        if !valid_field(value) {
            return Err(Error::Invalid);
        }
        Ok(value)
    }
}

pub fn decode<'a>(bytes: &'a [u8], expected: &[u8; 32]) -> Result<Artifact<'a>, Error> {
    if bytes.len() > MAX_BYTES {
        return Err(Error::Budget);
    }
    let mut reader = Reader { rest: bytes };
    if reader.take(MAGIC.len())? != MAGIC {
        return Err(Error::Invalid);
    }
    if reader.take(32)? != expected {
        return Err(Error::Identity);
    }
    let terminal = match reader.take(1)?[0] {
        0 => Terminal::Pass,
        1 => Terminal::Fail,
        _ => return Err(Error::Invalid),
    };
    let count = reader.count(MAX_STEPS)?;
    let mut steps = Vec::new();
    let mut last = None;
    for _ in 0..count {
        let time = reader.u64()?;
        if last.is_some_and(|previous| time < previous) {
            return Err(Error::Invalid);
        }
        last = Some(time);
        let count = reader.count(MAX_ENABLED)?;
        let mut enabled = Vec::new();
        for _ in 0..count {
            enabled.push(reader.id()?);
        }
        let selected = reader.id()?;
        if !valid_choices(&enabled, selected) {
            return Err(Error::Invalid);
        }
        let count = reader.count(MAX_EVENTS)?;
        let mut events = Vec::new();
        for _ in 0..count {
            events.push(Event {
                actor: reader.field()?,
                kind: reader.field()?,
                value: reader.field()?,
            });
        }
        steps.push(Step {
            time,
            enabled,
            selected,
            events,
        });
    }
    if !reader.rest.is_empty() {
        return Err(Error::Trailing);
    }
    Ok(Artifact {
        build: *expected,
        terminal,
        steps,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const BUILD: [u8; 32] = [7; 32];
    const A: ChoiceId = ChoiceId {
        actor: 1,
        generation: 2,
        operation: 3,
    };

    fn fixture() -> Artifact<'static> {
        Artifact {
            build: BUILD,
            terminal: Terminal::Fail,
            steps: vec![Step {
                time: 9,
                enabled: vec![A],
                selected: A,
                events: vec![Event {
                    actor: "a",
                    kind: "assert",
                    value: "failure",
                }],
            }],
        }
    }

    #[test]
    fn canonical_roundtrip_and_all_truncations() {
        let artifact = fixture();
        let raw = encode(&artifact).unwrap();
        // Independent JS oracle, not derived from the Rust encoder.
        let golden = concat!(
            "4154525001070707070707070707070707070707070707070707070707070707",
            "0707070707010000000100000000000000090000000100000000000000010000",
            "0000000000020000000000000003000000000000000100000000000000020000",
            "0000000000030000000100000001610000000661737365727400000007666169",
            "6c757265",
        );
        let expected: Vec<u8> = golden
            .as_bytes()
            .chunks_exact(2)
            .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
            .collect();
        assert_eq!(raw, expected);
        assert_eq!(decode(&raw, &BUILD).unwrap(), artifact);
        assert_eq!(encode(&decode(&raw, &BUILD).unwrap()).unwrap(), raw);
        for end in 0..raw.len() {
            assert!(decode(&raw[..end], &BUILD).is_err(), "prefix={end}");
        }
        assert_eq!(decode(&raw, &[8; 32]), Err(Error::Identity));
        let mut extra = raw;
        extra.push(0);
        assert_eq!(decode(&extra, &BUILD), Err(Error::Trailing));
    }

    #[test]
    fn reject_invalid_shape_and_bounds() {
        let mut artifact = fixture();
        artifact.steps[0].enabled.push(A);
        assert_eq!(encode(&artifact), Err(Error::Invalid));
        let mut artifact = fixture();
        artifact.steps[0].events[0].value = "\n";
        assert_eq!(encode(&artifact), Err(Error::Invalid));
        let raw = vec![0; MAX_BYTES + 1];
        assert_eq!(decode(&raw, &BUILD), Err(Error::Budget));
    }
}
