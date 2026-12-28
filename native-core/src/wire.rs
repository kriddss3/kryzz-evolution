//! Shared framing only. No host fixtures, model keys or checks are linked into the worker.
use serde::{
    Deserialize, Deserializer,
    de::{self, MapAccess, SeqAccess, Visitor},
};
use serde_json::{Map, Number, Value};
use sha2::{Digest, Sha256};
use std::fmt;
use std::io::{BufRead, Read, Write};

pub type V = Value;
pub type R<T> = Result<T, &'static str>;
pub const LIMIT: usize = 1_600_000;
pub fn ensure(cond: bool, reason: &'static str) -> R<()> {
    if cond { Ok(()) } else { Err(reason) }
}
pub fn txt(v: &V) -> R<&str> {
    v.as_str().ok_or("string_required")
}
pub fn arr(v: &V) -> R<&Vec<V>> {
    v.as_array().ok_or("array_required")
}
pub fn obj(v: &V) -> R<&Map<String, V>> {
    v.as_object().ok_or("object_required")
}
pub fn hash(b: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(b.as_ref()))
}

struct Strict(V);
struct Values;
impl<'de> Deserialize<'de> for Strict {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_any(Values)
    }
}
impl<'de> Visitor<'de> for Values {
    type Value = Strict;
    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("strict JSON")
    }
    fn visit_unit<E>(self) -> Result<Strict, E> {
        Ok(Strict(V::Null))
    }
    fn visit_bool<E>(self, x: bool) -> Result<Strict, E> {
        Ok(Strict(x.into()))
    }
    fn visit_i64<E>(self, x: i64) -> Result<Strict, E> {
        Ok(Strict(x.into()))
    }
    fn visit_u64<E>(self, x: u64) -> Result<Strict, E> {
        Ok(Strict(x.into()))
    }
    fn visit_f64<E: de::Error>(self, x: f64) -> Result<Strict, E> {
        Number::from_f64(x)
            .map(|n| Strict(V::Number(n)))
            .ok_or_else(|| E::custom("finite numbers only"))
    }
    fn visit_str<E>(self, x: &str) -> Result<Strict, E> {
        Ok(Strict(x.into()))
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Strict, A::Error> {
        let mut values = vec![];
        while let Some(Strict(x)) = seq.next_element()? {
            if values.len() >= 4096 {
                return Err(de::Error::custom("array limit"));
            }
            values.push(x);
        }
        Ok(Strict(V::Array(values)))
    }
    fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Strict, M::Error> {
        let mut values = Map::new();
        while let Some(k) = map.next_key::<String>()? {
            if values.len() >= 4096 || values.contains_key(&k) {
                return Err(de::Error::custom("invalid map"));
            }
            let Strict(v) = map.next_value()?;
            values.insert(k, v);
        }
        Ok(Strict(V::Object(values)))
    }
}
pub fn parse(data: impl AsRef<[u8]>) -> R<V> {
    serde_json::from_slice::<Strict>(data.as_ref())
        .map(|v| v.0)
        .map_err(|_| "invalid_json")
}
pub fn read_line(r: &mut impl BufRead, max: usize) -> R<Option<Vec<u8>>> {
    let mut buf = Vec::new();
    let n = r
        .take((max + 1) as u64)
        .read_until(b'\n', &mut buf)
        .map_err(|_| "io_error")?;
    if n == 0 {
        return Ok(None);
    }
    ensure(n <= max && buf.last() == Some(&b'\n'), "invalid_frame")?;
    Ok(Some(buf))
}
pub fn send(v: &V) -> R<()> {
    let mut out = std::io::stdout().lock();
    let s = v.to_string();
    ensure(s.len() < LIMIT, "output_too_large")?;
    writeln!(out, "{s}")
        .and_then(|()| out.flush())
        .map_err(|_| "closed_pipe")
}
