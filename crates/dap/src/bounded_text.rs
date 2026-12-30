//! Bounded passive decoding of recognized OpenJDK char[] and compact-string layouts.

use crate::jdwp::{FieldInfo, Value, Vm};

const MAX_STRING_UNITS: i32 = 256;

pub(crate) fn instance_field(fields: &[FieldInfo], name: &str, signature: &str) -> Option<u64> {
    fields
        .iter()
        .find(|f| f.name == name && f.signature == signature && !f.is_static())
        .map(|f| f.id)
}

/// Read at most 256 UTF-16 code units (512 compact UTF16 bytes) from a
/// known backing array. The optional live length distinguishes mutable
/// builders from immutable Strings; never fetch unused capacity.
pub(crate) fn read(
    vm: &Vm,
    array: u64,
    coder: Option<i8>,
    live_units: Option<i32>,
) -> Option<String> {
    let array_type = vm.class_signature(vm.object_type(array).ok()?).ok()?;
    if array_type != if coder.is_some() { "[B" } else { "[C" } {
        return None;
    }
    let capacity = vm.array_length(array).ok()?;
    let capacity_units = match coder {
        None | Some(0) => capacity,
        Some(1) if capacity % 2 == 0 => capacity / 2,
        _ => return None,
    };
    // A String occupies its full backing array; a builder reserves extra
    // capacity and may contain discarded bytes after its logical end.
    let units = live_units.unwrap_or(capacity_units);
    if capacity_units < 0 || units > capacity_units || !(0..=MAX_STRING_UNITS).contains(&units) {
        return None;
    }
    if units == 0 {
        return Some(String::new());
    }
    let length = if coder == Some(1) { units * 2 } else { units };
    let values = vm.array_values(array, 0, length).ok()?;
    if values.len() != length as usize {
        return None;
    }
    let units = match coder {
        None => values
            .iter()
            .map(|v| match v {
                Value::Char(c) => Some(*c),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()?,
        Some(0) => values
            .iter()
            .map(|v| match v {
                Value::Byte(b) => Some(*b as u8 as u16),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()?,
        Some(1) => {
            // The byte order belongs to the target VM, not the adapter host.
            let little_endian = utf16_little_endian(vm)?;
            values
                .chunks(2)
                .map(|pair| match pair {
                    [Value::Byte(a), Value::Byte(b)] => {
                        let bytes = [*a as u8, *b as u8];
                        Some(if little_endian {
                            u16::from_le_bytes(bytes)
                        } else {
                            u16::from_be_bytes(bytes)
                        })
                    }
                    _ => None,
                })
                .collect::<Option<Vec<_>>>()?
        }
        _ => return None,
    };
    String::from_utf16(&units).ok()
}

/// Inspect only an already-initialized bootstrap StringUTF16 class. Never load
/// or initialize a target class to discover its endian-dependent representation.
fn utf16_little_endian(vm: &Vm) -> Option<bool> {
    const INITIALIZED: i32 = 4;
    let mut classes = vm
        .classes_by_signature("Ljava/lang/StringUTF16;")
        .ok()?
        .into_iter()
        .filter(|&(_, class, status)| {
            status & INITIALIZED != 0 && vm.class_loader(class).ok() == Some(0)
        });
    let (_, class, _) = classes.next()?;
    if classes.next().is_some() {
        return None;
    }
    let fields = vm.fields(class).ok()?;
    let shift = |name: &str| {
        fields
            .iter()
            .find(|f| f.name == name && f.signature == "I" && f.is_static() && f.is_final())
            .map(|f| f.id)
    };
    match vm
        .static_values(class, &[shift("HI_BYTE_SHIFT")?, shift("LO_BYTE_SHIFT")?])
        .ok()?
        .as_slice()
    {
        [Value::Int(0), Value::Int(8)] => Some(true),
        [Value::Int(8), Value::Int(0)] => Some(false),
        _ => None,
    }
}
