//! MessagePack, the binary form of JSON MIOpen serializes solutions and execution plans in (nlohmann::json's
//! `to_msgpack` and `from_msgpack`): values, their encoding in the shortest forms, and a reader that refuses what
//! is not one well-formed value.

use crate::entry::R;
use zlocm_dnn_sys::miopenStatus_t::*;

/// What MIOpen returns for bytes it cannot read as the plan's JSON: the parse and type errors of its JSON library,
/// caught as `std::exception`.
pub const MALFORMED: u32 = miopenStatusUnknownError;

/// The deepest nesting read; zlocm's plans need seven levels, MIOpen's solutions about as many.
pub const MAX_DEPTH: usize = 16;

/// A MessagePack value.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Nil,
    Bool(bool),
    /// Any integer, signed 64-bit or unsigned 64-bit.
    Int(i128),
    Float(f64),
    Str(String),
    Bin(Vec<u8>),
    Array(Vec<Value>),
    Map(Vec<(Value, Value)>),
}

impl Value {
    pub fn str(s: &str) -> Self {
        Self::Str(s.to_owned())
    }

    pub fn map(members: Vec<(&str, Value)>) -> Self {
        Self::Map(members.into_iter().map(|(k, v)| (Self::str(k), v)).collect())
    }

    /// The member `key` of a map; `None` when absent or not a map.
    pub fn member(&self, key: &str) -> Option<&Value> {
        let Self::Map(m) = self else { return None };
        m.iter().find(|(k, _)| matches!(k, Self::Str(s) if s == key)).map(|(_, v)| v)
    }

    /// The member `key`, which must be there.
    pub fn at(&self, key: &str) -> R<&Value> {
        self.member(key).ok_or(MALFORMED)
    }

    pub fn int(&self) -> R<i128> {
        match self {
            Self::Int(v) => Ok(*v),
            _ => Err(MALFORMED),
        }
    }

    /// An integer within `T`'s range.
    pub fn as_<T: TryFrom<i128>>(&self) -> R<T> {
        T::try_from(self.int()?).map_err(|_| MALFORMED)
    }

    /// A number: MIOpen's floats may be written as integers when they have no fraction.
    pub fn float(&self) -> R<f64> {
        match self {
            Self::Float(v) => Ok(*v),
            Self::Int(v) => Ok(*v as f64),
            _ => Err(MALFORMED),
        }
    }

    pub fn boolean(&self) -> R<bool> {
        match self {
            Self::Bool(b) => Ok(*b),
            _ => Err(MALFORMED),
        }
    }

    pub fn string(&self) -> R<&str> {
        match self {
            Self::Str(s) => Ok(s),
            _ => Err(MALFORMED),
        }
    }

    pub fn array(&self) -> R<&[Value]> {
        match self {
            Self::Array(v) => Ok(v),
            _ => Err(MALFORMED),
        }
    }

    pub fn write(&self, out: &mut Vec<u8>) {
        match self {
            Self::Nil => out.push(0xc0),
            Self::Bool(b) => out.push(if *b { 0xc3 } else { 0xc2 }),
            Self::Int(v) => write_int(*v, out),
            Self::Float(v) => {
                out.push(0xcb);
                out.extend(v.to_be_bytes());
            }
            Self::Str(s) => {
                let n = s.len();
                if n < 32 {
                    out.push(0xa0 | n as u8);
                } else {
                    write_len(n, [0xd9, 0xda, 0xdb], out);
                }
                out.extend(s.as_bytes());
            }
            Self::Bin(b) => {
                write_len(b.len(), [0xc4, 0xc5, 0xc6], out);
                out.extend(b);
            }
            Self::Array(v) => {
                if v.len() < 16 {
                    out.push(0x90 | v.len() as u8);
                } else {
                    write_len16(v.len(), [0xdc, 0xdd], out);
                }
                for x in v {
                    x.write(out);
                }
            }
            Self::Map(m) => {
                if m.len() < 16 {
                    out.push(0x80 | m.len() as u8);
                } else {
                    write_len16(m.len(), [0xde, 0xdf], out);
                }
                for (k, v) in m {
                    k.write(out);
                    v.write(out);
                }
            }
        }
    }
}

impl Value {
    /// The bytes `nlohmann::json::to_msgpack` writes for this value as MIOpen builds its JSON: an object's members
    /// in the order of their keys' bytes (its `std::map`), a float as float 32 when that holds it exactly and as
    /// float 64 otherwise (`binary_writer::write_compact_float`), the rest as `write`.
    pub fn write_json(&self, out: &mut Vec<u8>) {
        match self {
            Self::Float(v) => {
                let f = *v as f32;
                // Within float's finite range and exact: neither NaN nor an infinity.
                if (f64::from(f32::MIN)..=f64::from(f32::MAX)).contains(v) && f64::from(f) == *v {
                    out.push(0xca);
                    out.extend(f.to_be_bytes());
                } else {
                    out.push(0xcb);
                    out.extend(v.to_be_bytes());
                }
            }
            Self::Array(v) => {
                Self::Array(Vec::new()).header(v.len(), out);
                for x in v {
                    x.write_json(out);
                }
            }
            Self::Map(m) => {
                let mut sorted: Vec<&(Value, Value)> = m.iter().collect();
                sorted.sort_by(|a, b| match (&a.0, &b.0) {
                    (Self::Str(x), Self::Str(y)) => x.as_bytes().cmp(y.as_bytes()),
                    _ => std::cmp::Ordering::Equal,
                });
                Self::Map(Vec::new()).header(m.len(), out);
                for (k, v) in sorted {
                    k.write_json(out);
                    v.write_json(out);
                }
            }
            _ => self.write(out),
        }
    }

    /// The header of an array or map of `n` elements (`self` names the kind).
    fn header(&self, n: usize, out: &mut Vec<u8>) {
        let (fix, tags) = if matches!(self, Self::Map(_)) { (0x80, [0xde, 0xdf]) } else { (0x90, [0xdc, 0xdd]) };
        if n < 16 {
            out.push(fix | n as u8);
        } else {
            write_len16(n, tags, out);
        }
    }
}

/// An integer in its shortest MessagePack form (`v` within i64 or u64).
fn write_int(v: i128, out: &mut Vec<u8>) {
    if (0..128).contains(&v) {
        out.push(v as u8);
    } else if (-32..0).contains(&v) {
        out.push(v as i8 as u8);
    } else if v >= 0 {
        if v <= u8::MAX.into() {
            out.extend([0xcc, v as u8]);
        } else if v <= u16::MAX.into() {
            out.push(0xcd);
            out.extend((v as u16).to_be_bytes());
        } else if v <= u32::MAX.into() {
            out.push(0xce);
            out.extend((v as u32).to_be_bytes());
        } else {
            out.push(0xcf);
            out.extend((v as u64).to_be_bytes());
        }
    } else if v >= i8::MIN.into() {
        out.extend([0xd0, v as i8 as u8]);
    } else if v >= i16::MIN.into() {
        out.push(0xd1);
        out.extend((v as i16).to_be_bytes());
    } else if v >= i32::MIN.into() {
        out.push(0xd2);
        out.extend((v as i32).to_be_bytes());
    } else {
        out.push(0xd3);
        out.extend((v as i64).to_be_bytes());
    }
}

/// A length with an 8-, 16- or 32-bit count.
fn write_len(n: usize, tags: [u8; 3], out: &mut Vec<u8>) {
    if n <= u8::MAX as usize {
        out.extend([tags[0], n as u8]);
    } else {
        write_len16(n, [tags[1], tags[2]], out);
    }
}

/// A length with a 16- or 32-bit count.
fn write_len16(n: usize, tags: [u8; 2], out: &mut Vec<u8>) {
    if n <= u16::MAX as usize {
        out.push(tags[0]);
        out.extend((n as u16).to_be_bytes());
    } else {
        out.push(tags[1]);
        out.extend((n as u32).to_be_bytes());
    }
}

/// Reads MessagePack values from bytes.
pub struct Reader<'a> {
    pub b: &'a [u8],
    pub at: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> R<&[u8]> {
        let end = self.at.checked_add(n).filter(|&e| e <= self.b.len()).ok_or(MALFORMED)?;
        let s = &self.b[self.at..end];
        self.at = end;
        Ok(s)
    }

    fn be(&mut self, n: usize) -> R<u64> {
        Ok(self.take(n)?.iter().fold(0u64, |a, &x| (a << 8) | u64::from(x)))
    }

    /// A count of elements still to come, each at least a byte: larger counts are refused before allocating.
    fn count(&mut self, n: u64) -> R<usize> {
        let n = usize::try_from(n).map_err(|_| MALFORMED)?;
        if n > self.b.len() - self.at {
            return Err(MALFORMED);
        }
        Ok(n)
    }

    pub fn value(&mut self, depth: usize) -> R<Value> {
        if depth > MAX_DEPTH {
            return Err(MALFORMED);
        }
        let tag = self.take(1)?[0];
        Ok(match tag {
            0x00..=0x7f => Value::Int(tag.into()),
            0xe0..=0xff => Value::Int((tag as i8).into()),
            0xc0 => Value::Nil,
            0xc2 => Value::Bool(false),
            0xc3 => Value::Bool(true),
            0xcc..=0xcf => {
                let n = 1 << (tag - 0xcc);
                Value::Int(self.be(n)?.into())
            }
            0xd0..=0xd3 => {
                let n = 1 << (tag - 0xd0);
                let v = self.be(n)?;
                let shift = 64 - 8 * n as u32;
                Value::Int((((v << shift) as i64) >> shift).into())
            }
            0xca => Value::Float(f32::from_bits(self.be(4)? as u32).into()),
            0xcb => Value::Float(f64::from_bits(self.be(8)?)),
            0xa0..=0xbf | 0xd9..=0xdb => {
                let n = match tag {
                    0xd9..=0xdb => {
                        let w = 1 << (tag - 0xd9);
                        self.be(w)?
                    }
                    _ => u64::from(tag & 0x1f),
                };
                let n = usize::try_from(n).map_err(|_| MALFORMED)?;
                Value::Str(String::from_utf8(self.take(n)?.to_vec()).map_err(|_| MALFORMED)?)
            }
            0xc4..=0xc6 => {
                let w = 1 << (tag - 0xc4);
                let n = usize::try_from(self.be(w)?).map_err(|_| MALFORMED)?;
                Value::Bin(self.take(n)?.to_vec())
            }
            0x90..=0x9f | 0xdc | 0xdd => {
                let n = match tag {
                    0xdc => self.be(2)?,
                    0xdd => self.be(4)?,
                    _ => u64::from(tag & 0x0f),
                };
                let n = self.count(n)?;
                Value::Array((0..n).map(|_| self.value(depth + 1)).collect::<R<_>>()?)
            }
            0x80..=0x8f | 0xde | 0xdf => {
                let n = match tag {
                    0xde => self.be(2)?,
                    0xdf => self.be(4)?,
                    _ => u64::from(tag & 0x0f),
                };
                let n = self.count(n)?;
                Value::Map((0..n).map(|_| Ok((self.value(depth + 1)?, self.value(depth + 1)?))).collect::<R<_>>()?)
            }
            // Extension types and the unused tag.
            _ => return Err(MALFORMED),
        })
    }
}

/// The one value of `b` and the bytes after it.
pub fn read(b: &[u8]) -> R<(Value, &[u8])> {
    let mut r = Reader { b, at: 0 };
    let v = r.value(0)?;
    Ok((v, &b[r.at..]))
}
