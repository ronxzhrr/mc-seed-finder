//! Headerless L0 pools of 16-byte little-endian records and streaming JSONL pools.
//! Each pool kind defines its score and direction: quad huts store the
//! enclosing radius in centi-blocks, so lower is better.
use std::io::{self, BufRead, Write};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Record {
    pub seed48: u64,
    pub score: u32,
    pub meta: u32,
}

impl Record {
    /// Append one record at the writer's current position.
    pub fn write_to(&self, out: &mut impl Write) -> io::Result<()> {
        out.write_all(&self.seed48.to_le_bytes())?;
        out.write_all(&self.score.to_le_bytes())?;
        out.write_all(&self.meta.to_le_bytes())
    }

    fn read_from(input: &mut impl BufRead) -> io::Result<Option<Self>> {
        if input.fill_buf()?.is_empty() {
            return Ok(None);
        }
        let mut bytes = [0; 16];
        input.read_exact(&mut bytes)?;
        Ok(Some(Self {
            seed48: u64::from_le_bytes(bytes[..8].try_into().unwrap()),
            score: u32::from_le_bytes(bytes[8..12].try_into().unwrap()),
            meta: u32::from_le_bytes(bytes[12..].try_into().unwrap()),
        }))
    }
}

/// Stop at EOF or after the first error, including a truncated final record.
pub fn records(mut input: impl BufRead) -> impl Iterator<Item = io::Result<Record>> {
    let mut done = false;
    std::iter::from_fn(move || {
        if done {
            return None;
        }
        let next = Record::read_from(&mut input);
        done = !matches!(next, Ok(Some(_)));
        next.transpose()
    })
}

/// Decode one JSON value per line, retaining line numbers in diagnostics.
pub fn json_lines<T: serde::de::DeserializeOwned>(
    input: impl BufRead,
) -> impl Iterator<Item = io::Result<T>> {
    input.lines().enumerate().map(|(i, line)| {
        serde_json::from_str(&line?)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("line {}: {e}", i + 1)))
    })
}

/// One world or structure seed and its remaining fields as a JSON object.
pub struct SeedRow {
    pub seed: i64,
    pub structure: bool,
    pub input: String,
}

/// Keep non-seed fields as JSON text. A round trip through Value rounds
/// large numbers and silently collapses repeated seed keys. Let serde_json
/// parse each key and value, using byte offsets to copy complete fields.
pub fn seed_row(line: &str) -> Result<Option<SeedRow>, String> {
    fn token<T: serde::de::DeserializeOwned>(text: &mut &str) -> Result<T, String> {
        let mut stream = serde_json::Deserializer::from_str(text).into_iter::<T>();
        let value = stream
            .next()
            .ok_or("missing JSON value")?
            .map_err(|e| e.to_string())?;
        *text = &text[stream.byte_offset()..];
        Ok(value)
    }

    let whitespace = [' ', '\r', '\n', '\t'];
    let line = line.trim_matches(whitespace);
    if line.is_empty() {
        return Ok(None);
    }
    let mut rest = line
        .strip_prefix('{')
        .and_then(|s| s.strip_suffix('}'))
        .ok_or("expected a JSON object")?
        .trim_matches(whitespace);
    let mut input = String::from("{");
    let mut seed = None;
    let invalid = "expected exactly one of seed or seed48";
    while !rest.is_empty() {
        let start = rest;
        let key: String = token(&mut rest)?;
        rest = rest
            .trim_start_matches(whitespace)
            .strip_prefix(':')
            .ok_or("expected ':'")?;
        let value = rest.trim_start_matches(whitespace);
        token::<serde::de::IgnoredAny>(&mut rest)?;
        if matches!(key.as_str(), "seed" | "seed48") {
            if seed.is_some() {
                return Err(invalid.into());
            }
            let number = value[..value.len() - rest.len()]
                .parse::<i64>()
                .map_err(|_| format!("{key} must be an i64 integer"))?;
            let structure = key == "seed48";
            if structure && !(0..1 << 48).contains(&number) {
                return Err("seed48 must be in 0..281474976710656".into());
            }
            seed = Some((number, structure));
        } else {
            if input.len() > 1 {
                input.push(',');
            }
            input.push_str(&start[..start.len() - rest.len()]);
        }
        rest = rest.trim_start_matches(whitespace);
        if !rest.is_empty() {
            rest = rest
                .strip_prefix(',')
                .ok_or("expected ','")?
                .trim_start_matches(whitespace);
            if rest.is_empty() {
                return Err("trailing comma".into());
            }
        }
    }
    let (seed, structure) = seed.ok_or(invalid)?;
    input.push('}');
    Ok(Some(SeedRow {
        seed,
        structure,
        input,
    }))
}

pub fn write_json_line(out: &mut impl Write, row: &impl serde::Serialize) -> io::Result<()> {
    serde_json::to_writer(&mut *out, row)?;
    out.write_all(b"\n")
}

/// Self-contained L1 row. Count and displacement alone cannot reconstruct
/// asymmetric bounds, so both region radii travel with the family.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct Joined {
    pub a: u64,
    pub a_score: u32,
    pub a_meta: u32,
    pub b: u64,
    pub b_score: u32,
    pub b_meta: u32,
    pub offset: [i64; 2],
    pub seeds: u128,
    pub ra: i64,
    pub rb: i64,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct Seed {
    pub seed48: u64,
    pub a_window: [i64; 2],
    pub b_window: [i64; 2],
    pub a_score: u32,
    pub a_meta: u32,
    pub b_score: u32,
    pub b_meta: u32,
}

impl Joined {
    /// Validate a complete family before yielding its first seed.
    pub fn expand(&self) -> io::Result<impl Iterator<Item = Seed> + '_> {
        let (ra, rb) = (self.ra, self.rb);
        let family = crate::lattice::Family {
            a: 0,
            b: 0,
            offset: self.offset,
        };
        if self.a >= 1 << 48
            || self.b >= 1 << 48
            || ra < 0
            || rb < 0
            || self.seeds == 0
            || family.seed_count(ra, rb) != self.seeds
            || crate::lattice::window_of(self.a as i64 - self.b as i64) != self.offset
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid pool family",
            ));
        }
        let [dx, dz] = self.offset;
        let [xs, zs] = family.bounds(ra, rb);
        Ok(xs.flat_map(move |x| {
            zs.clone().map(move |z| Seed {
                seed48: crate::quad::move_to(self.a as i64, x, z) as u64,
                a_window: [x, z],
                b_window: [x - dx, z - dz],
                a_score: self.a_score,
                a_meta: self.a_meta,
                b_score: self.b_score,
                b_meta: self.b_meta,
            })
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_append_in_little_endian_order() {
        let first = Record {
            seed48: 0x0605_0403_0201,
            score: 0x0c0b_0a09,
            meta: 0x100f_0e0d,
        };
        let second = Record { seed48: 7, ..first };
        let mut bytes = Vec::new();
        first.write_to(&mut bytes).unwrap();
        second.write_to(&mut bytes).unwrap();
        assert_eq!(bytes.len(), 32);
        assert_eq!(
            &bytes[..16],
            &[1, 2, 3, 4, 5, 6, 0, 0, 9, 10, 11, 12, 13, 14, 15, 16]
        );
        let read = records(bytes.as_slice())
            .collect::<io::Result<Vec<_>>>()
            .unwrap();
        assert_eq!(read, [first, second]);
    }

    #[test]
    fn partial_record_is_an_error_at_eof() {
        assert!(records(&[][..]).next().is_none());
        for len in 1..16 {
            let mut read = records(&[0; 16][..len]);
            assert_eq!(
                read.next().unwrap().unwrap_err().kind(),
                io::ErrorKind::UnexpectedEof
            );
            assert!(read.next().is_none());
        }
    }
}
