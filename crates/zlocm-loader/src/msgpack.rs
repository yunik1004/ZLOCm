//! The subset of MessagePack AMDGPU code object metadata uses.

use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Nil,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    Bin(Vec<u8>),
    Array(Vec<Value>),
    Map(Vec<(Value, Value)>),
}

impl Value {
    /// The value of map key `key`.
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Map(m) => m.iter().find(|(k, _)| matches!(k, Value::Str(s) if s == key)).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn as_int(&self) -> Option<i64> {
        match self {
            Value::Int(i) => Some(*i),
            _ => None,
        }
    }
    pub fn as_array(&self) -> &[Value] {
        match self {
            Value::Array(a) => a,
            _ => &[],
        }
    }
}

/// Parses one value from the start of `b`.
pub fn parse(b: &[u8]) -> Result<Value> {
    let mut at = 0;
    value(b, &mut at, 0)
}

fn take<'a>(b: &'a [u8], at: &mut usize, n: usize) -> Result<&'a [u8]> {
    let end =
        at.checked_add(n).filter(|&end| end <= b.len()).ok_or_else(|| Error::Format("truncated MessagePack".into()))?;
    let s = &b[*at..end];
    *at = end;
    Ok(s)
}

fn uint(b: &[u8], at: &mut usize, n: usize) -> Result<u64> {
    Ok(take(b, at, n)?.iter().fold(0u64, |v, &x| v << 8 | x as u64))
}

fn value(b: &[u8], at: &mut usize, depth: usize) -> Result<Value> {
    // AMDGPU metadata nests maps and arrays a few levels deep.
    if depth >= 64 {
        return Err(Error::Format("MessagePack nesting exceeds 64 levels".into()));
    }
    let t = take(b, at, 1)?[0];
    let str = |b: &[u8], at: &mut usize, n: usize| -> Result<Value> {
        Ok(Value::Str(String::from_utf8_lossy(take(b, at, n)?).into_owned()))
    };
    let array = |b: &[u8], at: &mut usize, n: usize| -> Result<Value> {
        if n > b.len() - *at {
            return Err(Error::Format("truncated MessagePack array".into()));
        }
        (0..n).map(|_| value(b, at, depth + 1)).collect::<Result<_>>().map(Value::Array)
    };
    let map = |b: &[u8], at: &mut usize, n: usize| -> Result<Value> {
        if n > (b.len() - *at) / 2 {
            return Err(Error::Format("truncated MessagePack map".into()));
        }
        (0..n).map(|_| Ok((value(b, at, depth + 1)?, value(b, at, depth + 1)?))).collect::<Result<_>>().map(Value::Map)
    };
    Ok(match t {
        0x00..=0x7f => Value::Int(t as i64),
        0x80..=0x8f => map(b, at, (t & 0xf) as usize)?,
        0x90..=0x9f => array(b, at, (t & 0xf) as usize)?,
        0xa0..=0xbf => str(b, at, (t & 0x1f) as usize)?,
        0xc0 => Value::Nil,
        0xc2 => Value::Bool(false),
        0xc3 => Value::Bool(true),
        0xc4..=0xc6 => {
            let n = uint(b, at, 1 << (t - 0xc4))? as usize;
            Value::Bin(take(b, at, n)?.to_vec())
        }
        0xca => Value::Float(f32::from_bits(uint(b, at, 4)? as u32) as f64),
        0xcb => Value::Float(f64::from_bits(uint(b, at, 8)?)),
        0xcc..=0xcf => Value::Int(uint(b, at, 1 << (t - 0xcc))? as i64),
        0xd0 => Value::Int(uint(b, at, 1)? as i8 as i64),
        0xd1 => Value::Int(uint(b, at, 2)? as i16 as i64),
        0xd2 => Value::Int(uint(b, at, 4)? as i32 as i64),
        0xd3 => Value::Int(uint(b, at, 8)? as i64),
        0xd9..=0xdb => {
            let n = uint(b, at, 1 << (t - 0xd9))? as usize;
            str(b, at, n)?
        }
        0xdc | 0xdd => {
            let n = uint(b, at, 2 << (t - 0xdc))? as usize;
            array(b, at, n)?
        }
        0xde | 0xdf => {
            let n = uint(b, at, 2 << (t - 0xde))? as usize;
            map(b, at, n)?
        }
        0xe0..=0xff => Value::Int(t as i8 as i64),
        _ => return Err(Error::Unsupported(format!("MessagePack type {t:#x}"))),
    })
}
