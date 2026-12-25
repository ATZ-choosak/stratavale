//! How values are written as bytes to go between machines. Whatever comes in
//! may be broken or meant to do harm, so reading never trusts a length and
//! gives up instead of guessing.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;

use glam::{IVec3, Vec3};

use crate::world::block::Block;

/// Bytes still to be read.
pub struct Reader<'a>(pub &'a [u8]);

impl<'a> Reader<'a> {
    pub fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(taken)
    }
}

pub trait Wire: Sized {
    fn put(&self, out: &mut Vec<u8>);
    fn get(from: &mut Reader) -> Option<Self>;
}

pub fn encode(value: &impl Wire) -> Vec<u8> {
    let mut out = Vec::new();
    value.put(&mut out);
    out
}

/// The value these bytes stand for, if they stand for just one.
pub fn decode<T: Wire>(bytes: &[u8]) -> Option<T> {
    let mut reader = Reader(bytes);
    let value = T::get(&mut reader)?;
    reader.0.is_empty().then_some(value)
}

macro_rules! numbers {
    ($($t:ty),*) => {$(
        impl Wire for $t {
            fn put(&self, out: &mut Vec<u8>) {
                out.extend_from_slice(&self.to_le_bytes());
            }
            fn get(from: &mut Reader) -> Option<Self> {
                Some(<$t>::from_le_bytes(from.take(size_of::<$t>())?.try_into().ok()?))
            }
        }
    )*};
}
numbers!(u8, u16, u32, u64, i32);

impl Wire for f32 {
    fn put(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.to_le_bytes());
    }

    /// Infinities and the like become 0.
    fn get(from: &mut Reader) -> Option<Self> {
        let value = f32::from_le_bytes(from.take(4)?.try_into().ok()?);
        Some(if value.is_finite() { value } else { 0.0 })
    }
}

impl Wire for bool {
    fn put(&self, out: &mut Vec<u8>) {
        out.push(u8::from(*self));
    }

    fn get(from: &mut Reader) -> Option<Self> {
        Some(u8::get(from)? != 0)
    }
}

impl Wire for usize {
    fn put(&self, out: &mut Vec<u8>) {
        (*self as u32).put(out);
    }

    fn get(from: &mut Reader) -> Option<Self> {
        Some(u32::get(from)? as usize)
    }
}

impl Wire for String {
    fn put(&self, out: &mut Vec<u8>) {
        self.len().put(out);
        out.extend_from_slice(self.as_bytes());
    }

    fn get(from: &mut Reader) -> Option<Self> {
        let length = usize::get(from)?;
        String::from_utf8(from.take(length)?.to_vec()).ok()
    }
}

impl<T: Wire> Wire for Option<T> {
    fn put(&self, out: &mut Vec<u8>) {
        self.is_some().put(out);
        if let Some(value) = self {
            value.put(out);
        }
    }

    fn get(from: &mut Reader) -> Option<Self> {
        Some(if bool::get(from)? { Some(T::get(from)?) } else { None })
    }
}

impl<T: Wire> Wire for Vec<T> {
    fn put(&self, out: &mut Vec<u8>) {
        self.len().put(out);
        for value in self {
            value.put(out);
        }
    }

    fn get(from: &mut Reader) -> Option<Self> {
        let count = usize::get(from)?;
        // Nothing takes less than a byte, so more than this is a lie.
        if count > from.0.len() {
            return None;
        }
        let mut all = Vec::new();
        for _ in 0..count {
            all.push(T::get(from)?);
        }
        Some(all)
    }
}

impl<T: Wire, const N: usize> Wire for [T; N] {
    fn put(&self, out: &mut Vec<u8>) {
        for value in self {
            value.put(out);
        }
    }

    fn get(from: &mut Reader) -> Option<Self> {
        let mut all = Vec::with_capacity(N);
        for _ in 0..N {
            all.push(T::get(from)?);
        }
        all.try_into().ok()
    }
}

macro_rules! tuples {
    ($(($($t:ident $i:tt),*)),*) => {$(
        impl<$($t: Wire),*> Wire for ($($t,)*) {
            fn put(&self, out: &mut Vec<u8>) {
                $(self.$i.put(out);)*
            }
            fn get(from: &mut Reader) -> Option<Self> {
                Some(($($t::get(from)?,)*))
            }
        }
    )*};
}
tuples!((A 0, B 1), (A 0, B 1, C 2));

impl<K: Wire + Ord + Hash, V: Wire> Wire for HashMap<K, V> {
    /// In order, so that the same map always gives the same bytes.
    fn put(&self, out: &mut Vec<u8>) {
        let mut all: Vec<_> = self.iter().collect();
        all.sort_by(|a, b| a.0.cmp(b.0));
        all.len().put(out);
        for (key, value) in all {
            key.put(out);
            value.put(out);
        }
    }

    fn get(from: &mut Reader) -> Option<Self> {
        Some(Vec::<(K, V)>::get(from)?.into_iter().collect())
    }
}

impl<K: Wire + Ord + Hash> Wire for HashSet<K> {
    fn put(&self, out: &mut Vec<u8>) {
        let mut all: Vec<_> = self.iter().collect();
        all.sort();
        all.len().put(out);
        for key in all {
            key.put(out);
        }
    }

    fn get(from: &mut Reader) -> Option<Self> {
        Some(Vec::<K>::get(from)?.into_iter().collect())
    }
}

impl Wire for Vec3 {
    fn put(&self, out: &mut Vec<u8>) {
        self.to_array().put(out);
    }

    fn get(from: &mut Reader) -> Option<Self> {
        <[f32; 3]>::get(from).map(Vec3::from_array)
    }
}

impl Wire for IVec3 {
    fn put(&self, out: &mut Vec<u8>) {
        self.to_array().put(out);
    }

    fn get(from: &mut Reader) -> Option<Self> {
        <[i32; 3]>::get(from).map(IVec3::from_array)
    }
}

impl Wire for Block {
    fn put(&self, out: &mut Vec<u8>) {
        (*self as u16).put(out);
    }

    fn get(from: &mut Reader) -> Option<Self> {
        Block::from_id(u16::get(from)?)
    }
}

/// Writes a struct field by field.
macro_rules! fields {
    ($($t:ident { $($f:ident),* $(,)? })*) => {$(
        impl Wire for $t {
            fn put(&self, out: &mut Vec<u8>) {
                $(self.$f.put(out);)*
            }
            fn get(from: &mut Reader) -> Option<Self> {
                $(let $f = Wire::get(from)?;)*
                Some($t { $($f),* })
            }
        }
    )*};
}

/// Writes an enum as a number, then what it holds.
macro_rules! variants {
    ($($t:ident { $($n:literal $v:ident $(($($a:ident),*))?),* $(,)? })*) => {$(
        impl Wire for $t {
            fn put(&self, out: &mut Vec<u8>) {
                match self {
                    $($t::$v $(($($a),*))? => {
                        out.push($n);
                        $($($a.put(out);)*)?
                    })*
                }
            }
            fn get(from: &mut Reader) -> Option<Self> {
                Some(match u8::get(from)? {
                    $($n => {
                        $($(let $a = Wire::get(from)?;)*)?
                        $t::$v $(($($a),*))?
                    })*
                    _ => return None,
                })
            }
        }
    )*};
}

/// Writes an enum as its place in the list of all of its kind.
macro_rules! listed {
    ($($t:ty: $all:expr),* $(,)?) => {$(
        impl Wire for $t {
            fn put(&self, out: &mut Vec<u8>) {
                out.push($all.iter().position(|v| v == self).unwrap_or(0) as u8);
            }
            fn get(from: &mut Reader) -> Option<Self> {
                $all.get(usize::from(u8::get(from)?)).copied()
            }
        }
    )*};
}

pub(super) use {fields, listed, variants};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_come_back_and_broken_bytes_do_not() {
        let value = (vec![Some(3u16), None], "จอบ".to_string(), [IVec3::new(-4, 5, 6); 2]);
        let bytes = encode(&value);
        assert_eq!(decode::<(Vec<Option<u16>>, String, [IVec3; 2])>(&bytes), Some(value));
        assert_eq!(decode::<Vec<u8>>(&[255, 255, 255, 255, 1]), None, "says it is far longer than it is");
        assert_eq!(decode::<Block>(&[255, 255]), None);
        assert_eq!(decode::<u16>(&[1, 2, 3]), None, "something left over");
        assert_eq!(decode::<f32>(&f32::NAN.to_le_bytes()), Some(0.0));
        for length in 0..bytes.len() {
            assert_eq!(decode::<(Vec<Option<u16>>, String, [IVec3; 2])>(&bytes[..length]), None);
        }
    }
}
