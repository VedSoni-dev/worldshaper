//! Reader for the postcard wire format, for bytes we do not trust.
//! Differences from `postcard::from_bytes`: every collection and string length is capped while decoding, floats
//! must be finite, leftover bytes are an error, and error text never contains anything from the input.
//! `dry` walks a value without interning any key, so the number of new `Sym`s a file would create is known first.
use serde::de::{self, DeserializeSeed, Deserializer, EnumAccess, IntoDeserializer, MapAccess, SeqAccess, VariantAccess, Visitor};
use serde::Deserialize;
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Malformed;
impl std::fmt::Display for Malformed { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("malformed data") } }
impl std::error::Error for Malformed {}
impl de::Error for Malformed { fn custom<T: std::fmt::Display>(_: T) -> Self { Malformed } }
type R<T> = Result<T, Malformed>;

/// Caps for one value: longest collection, longest string or byte run, and elements over all collections.
#[derive(Clone, Copy, Debug)]
pub struct Lim { pub seq: usize, pub text: usize, pub total: usize }

/// Distinct key-shaped strings seen by dry runs.
pub struct SymSet { seen: HashSet<Box<[u8]>>, cap: usize, pub over: bool }
impl SymSet {
    pub fn new(cap: usize) -> Self { SymSet { seen: HashSet::new(), cap, over: false } }
    fn note(&mut self, s: &str) {
        if s.is_empty() || s.len() > ws_types::sym::MAX_KEY_LEN || self.over { return; }
        if !s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b':' | b'.')) { return; }
        if self.seen.contains(s.as_bytes()) { return; }
        if self.seen.len() >= self.cap { self.over = true; return; }
        self.seen.insert(s.as_bytes().into());
    }
}

pub struct De<'de, 's> { b: &'de [u8], pos: usize, lim: Lim, total: usize, dry: Option<&'s mut SymSet> }

pub fn from_bytes<'a, T: Deserialize<'a>>(b: &'a [u8], lim: Lim) -> R<T> {
    let mut d = De { b, pos: 0, lim, total: 0, dry: None };
    let v = T::deserialize(&mut d)?;
    if d.pos != b.len() { return Err(Malformed); }
    Ok(v)
}
/// Walk the value, recording key-shaped strings. Every string is replaced by "", so nothing is interned.
pub fn dry<'a, T: Deserialize<'a>>(b: &'a [u8], lim: Lim, set: &mut SymSet) {
    let mut d = De { b, pos: 0, lim, total: 0, dry: Some(set) };
    let _ = T::deserialize(&mut d);
}

impl<'de> De<'de, '_> {
    fn byte(&mut self) -> R<u8> { let v = *self.b.get(self.pos).ok_or(Malformed)?; self.pos += 1; Ok(v) }
    fn take(&mut self, n: usize) -> R<&'de [u8]> {
        let end = self.pos.checked_add(n).ok_or(Malformed)?;
        let s = self.b.get(self.pos..end).ok_or(Malformed)?; self.pos = end; Ok(s)
    }
    fn left(&self) -> usize { self.b.len() - self.pos }
    fn varint(&mut self, max_bytes: usize, bits: u32) -> R<u128> {
        let mut v: u128 = 0;
        for i in 0..max_bytes {
            let b = self.byte()?;
            let part = (b & 0x7F) as u128;
            let shift = 7 * i as u32;
            if shift >= 128 || (part << shift) >> shift != part { return Err(Malformed); }
            v |= part << shift;
            if b & 0x80 == 0 { if bits < 128 && v >> bits != 0 { return Err(Malformed); } return Ok(v); }
        }
        Err(Malformed)
    }
    fn zig(&mut self, max_bytes: usize, bits: u32) -> R<i128> { let v = self.varint(max_bytes, bits)?; Ok(((v >> 1) as i128) ^ -((v & 1) as i128)) }
    fn len(&mut self) -> R<usize> { Ok(self.varint(10, 64)?.min(usize::MAX as u128) as usize) }
    fn text(&mut self) -> R<&'de str> {
        let n = self.len()?; if n > self.lim.text { return Err(Malformed); }
        std::str::from_utf8(self.take(n)?).map_err(|_| Malformed)
    }
    fn count(&mut self) -> R<usize> {
        let n = self.len()?;
        if n > self.lim.seq || n > self.left() { return Err(Malformed); }
        self.total += n; if self.total > self.lim.total { return Err(Malformed); }
        Ok(n)
    }
}

struct Items<'a, 'de, 's> { de: &'a mut De<'de, 's>, left: usize }
impl<'de> SeqAccess<'de> for Items<'_, 'de, '_> {
    type Error = Malformed;
    fn next_element_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> R<Option<T::Value>> {
        if self.left == 0 { return Ok(None); }
        self.left -= 1; seed.deserialize(&mut *self.de).map(Some)
    }
    fn size_hint(&self) -> Option<usize> { Some(self.left) }
}
impl<'de> MapAccess<'de> for Items<'_, 'de, '_> {
    type Error = Malformed;
    fn next_key_seed<K: DeserializeSeed<'de>>(&mut self, seed: K) -> R<Option<K::Value>> {
        if self.left == 0 { return Ok(None); }
        self.left -= 1; seed.deserialize(&mut *self.de).map(Some)
    }
    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> R<V::Value> { seed.deserialize(&mut *self.de) }
    fn size_hint(&self) -> Option<usize> { Some(self.left) }
}
impl<'de, 'a, 's> EnumAccess<'de> for &'a mut De<'de, 's> {
    type Error = Malformed; type Variant = Self;
    fn variant_seed<V: DeserializeSeed<'de>>(self, seed: V) -> R<(V::Value, Self)> {
        let ix = self.varint(5, 32)? as u32;
        let v = seed.deserialize(IntoDeserializer::<Malformed>::into_deserializer(ix))?;
        Ok((v, self))
    }
}
impl<'de, 'a, 's> VariantAccess<'de> for &'a mut De<'de, 's> {
    type Error = Malformed;
    fn unit_variant(self) -> R<()> { Ok(()) }
    fn newtype_variant_seed<T: DeserializeSeed<'de>>(self, seed: T) -> R<T::Value> { seed.deserialize(self) }
    fn tuple_variant<V: Visitor<'de>>(self, len: usize, v: V) -> R<V::Value> { v.visit_seq(Items { de: self, left: len }) }
    fn struct_variant<V: Visitor<'de>>(self, fields: &'static [&'static str], v: V) -> R<V::Value> { v.visit_seq(Items { de: self, left: fields.len() }) }
}

impl<'de, 'a, 's> Deserializer<'de> for &'a mut De<'de, 's> {
    type Error = Malformed;
    fn is_human_readable(&self) -> bool { false }
    fn deserialize_any<V: Visitor<'de>>(self, _: V) -> R<V::Value> { Err(Malformed) }
    fn deserialize_ignored_any<V: Visitor<'de>>(self, _: V) -> R<V::Value> { Err(Malformed) }
    fn deserialize_identifier<V: Visitor<'de>>(self, _: V) -> R<V::Value> { Err(Malformed) }
    fn deserialize_bool<V: Visitor<'de>>(self, v: V) -> R<V::Value> { match self.byte()? { 0 => v.visit_bool(false), 1 => v.visit_bool(true), _ => Err(Malformed) } }
    fn deserialize_i8<V: Visitor<'de>>(self, v: V) -> R<V::Value> { v.visit_i8(self.byte()? as i8) }
    fn deserialize_i16<V: Visitor<'de>>(self, v: V) -> R<V::Value> { v.visit_i16(self.zig(3, 16)? as i16) }
    fn deserialize_i32<V: Visitor<'de>>(self, v: V) -> R<V::Value> { v.visit_i32(self.zig(5, 32)? as i32) }
    fn deserialize_i64<V: Visitor<'de>>(self, v: V) -> R<V::Value> { v.visit_i64(self.zig(10, 64)? as i64) }
    fn deserialize_i128<V: Visitor<'de>>(self, v: V) -> R<V::Value> { v.visit_i128(self.zig(19, 128)?) }
    fn deserialize_u8<V: Visitor<'de>>(self, v: V) -> R<V::Value> { v.visit_u8(self.byte()?) }
    fn deserialize_u16<V: Visitor<'de>>(self, v: V) -> R<V::Value> { v.visit_u16(self.varint(3, 16)? as u16) }
    fn deserialize_u32<V: Visitor<'de>>(self, v: V) -> R<V::Value> { v.visit_u32(self.varint(5, 32)? as u32) }
    fn deserialize_u64<V: Visitor<'de>>(self, v: V) -> R<V::Value> { v.visit_u64(self.varint(10, 64)? as u64) }
    fn deserialize_u128<V: Visitor<'de>>(self, v: V) -> R<V::Value> { v.visit_u128(self.varint(19, 128)?) }
    fn deserialize_f32<V: Visitor<'de>>(self, v: V) -> R<V::Value> {
        let mut a = [0u8; 4]; a.copy_from_slice(self.take(4)?);
        let f = f32::from_le_bytes(a); if !f.is_finite() { return Err(Malformed); }
        v.visit_f32(if f == 0.0 { 0.0 } else { f })
    }
    fn deserialize_f64<V: Visitor<'de>>(self, v: V) -> R<V::Value> {
        let mut a = [0u8; 8]; a.copy_from_slice(self.take(8)?);
        let f = f64::from_le_bytes(a); if !f.is_finite() { return Err(Malformed); }
        v.visit_f64(if f == 0.0 { 0.0 } else { f })
    }
    fn deserialize_char<V: Visitor<'de>>(self, v: V) -> R<V::Value> {
        let s = self.text()?; let mut it = s.chars();
        match (it.next(), it.next()) { (Some(c), None) => v.visit_char(c), _ => Err(Malformed) }
    }
    fn deserialize_str<V: Visitor<'de>>(self, v: V) -> R<V::Value> {
        let s = self.text()?;
        match &mut self.dry { Some(set) => { set.note(s); v.visit_str("") } None => v.visit_borrowed_str(s) }
    }
    fn deserialize_string<V: Visitor<'de>>(self, v: V) -> R<V::Value> { self.deserialize_str(v) }
    fn deserialize_bytes<V: Visitor<'de>>(self, v: V) -> R<V::Value> {
        let n = self.len()?; if n > self.lim.text { return Err(Malformed); }
        v.visit_borrowed_bytes(self.take(n)?)
    }
    fn deserialize_byte_buf<V: Visitor<'de>>(self, v: V) -> R<V::Value> { self.deserialize_bytes(v) }
    fn deserialize_option<V: Visitor<'de>>(self, v: V) -> R<V::Value> { match self.byte()? { 0 => v.visit_none(), 1 => v.visit_some(self), _ => Err(Malformed) } }
    fn deserialize_unit<V: Visitor<'de>>(self, v: V) -> R<V::Value> { v.visit_unit() }
    fn deserialize_unit_struct<V: Visitor<'de>>(self, _: &'static str, v: V) -> R<V::Value> { v.visit_unit() }
    fn deserialize_newtype_struct<V: Visitor<'de>>(self, _: &'static str, v: V) -> R<V::Value> { v.visit_newtype_struct(self) }
    fn deserialize_seq<V: Visitor<'de>>(self, v: V) -> R<V::Value> { let left = self.count()?; v.visit_seq(Items { de: self, left }) }
    fn deserialize_tuple<V: Visitor<'de>>(self, len: usize, v: V) -> R<V::Value> { v.visit_seq(Items { de: self, left: len }) }
    fn deserialize_tuple_struct<V: Visitor<'de>>(self, _: &'static str, len: usize, v: V) -> R<V::Value> { v.visit_seq(Items { de: self, left: len }) }
    fn deserialize_map<V: Visitor<'de>>(self, v: V) -> R<V::Value> { let left = self.count()?; v.visit_map(Items { de: self, left }) }
    fn deserialize_struct<V: Visitor<'de>>(self, _: &'static str, fields: &'static [&'static str], v: V) -> R<V::Value> { v.visit_seq(Items { de: self, left: fields.len() }) }
    fn deserialize_enum<V: Visitor<'de>>(self, _: &'static str, _: &'static [&'static str], v: V) -> R<V::Value> { v.visit_enum(self) }
}
