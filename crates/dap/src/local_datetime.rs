//! Passive local-date/time summaries for recognized bootstrap JDK layouts.

use std::fmt::Write;

use crate::jdwp::{Value, Vm};

const DATE: &str = "Ljava/time/LocalDate;";
const TIME: &str = "Ljava/time/LocalTime;";
const DATE_TIME: &str = "Ljava/time/LocalDateTime;";
const OFFSET_DATE_TIME: &str = "Ljava/time/OffsetDateTime;";
const ZONED_DATE_TIME: &str = "Ljava/time/ZonedDateTime;";
const OFFSET: &str = "Ljava/time/ZoneOffset;";
const ZONE: &str = "Ljava/time/ZoneId;";
const REGION: &str = "Ljava/time/ZoneRegion;";
const STRING: &str = "Ljava/lang/String;";
const MAX_ZONE_ID_LEN: i32 = 512;

pub(crate) fn supports(signature: &str) -> bool {
    matches!(
        signature,
        DATE | TIME | DATE_TIME | OFFSET_DATE_TIME | ZONED_DATE_TIME
    )
}

/// Exact bootstrap types only. Missing fields, failed reads or invalid values
/// leave the ordinary expandable object label instead of guessing.
pub(crate) fn summary(vm: &Vm, id: u64, class: u64, signature: &str) -> Option<String> {
    if !supports(signature) || vm.class_loader(class).ok()? != 0 {
        return None;
    }
    match signature {
        DATE => read_date(vm, id, class),
        TIME => read_time(vm, id, class),
        DATE_TIME => read_date_time(vm, id, class),
        OFFSET_DATE_TIME | ZONED_DATE_TIME => read_offset_date_time(vm, id, class, signature),
        _ => None,
    }
}

fn known_child(vm: &Vm, value: &Value, signature: &str) -> Option<(u64, u64)> {
    let id = value.object_id()?;
    let class = vm.object_type(id).ok()?;
    if vm.class_signature(class).ok()? != signature || vm.class_loader(class).ok()? != 0 {
        return None;
    }
    Some((id, class))
}

fn fields(vm: &Vm, id: u64, class: u64, names: &[(&str, &str)]) -> Option<Vec<Value>> {
    let fields = vm.fields(class).ok()?;
    let ids: Vec<u64> = names
        .iter()
        .map(|&(name, signature)| {
            fields
                .iter()
                .find(|f| f.name == name && f.signature == signature && !f.is_static())
                .map(|f| f.id)
        })
        .collect::<Option<_>>()?;
    vm.object_values(id, &ids).ok()
}

fn read_date_time(vm: &Vm, id: u64, class: u64) -> Option<String> {
    let values = fields(vm, id, class, &[("date", DATE), ("time", TIME)])?;
    let [date, time] = values.as_slice() else {
        return None;
    };
    let (date_id, date_class) = known_child(vm, date, DATE)?;
    let (time_id, time_class) = known_child(vm, time, TIME)?;
    Some(format!(
        "{}T{}",
        read_date(vm, date_id, date_class)?,
        read_time(vm, time_id, time_class)?
    ))
}

fn read_offset_date_time(vm: &Vm, id: u64, class: u64, signature: &str) -> Option<String> {
    let zoned = signature == ZONED_DATE_TIME;
    let values = if zoned {
        fields(
            vm,
            id,
            class,
            &[("dateTime", DATE_TIME), ("offset", OFFSET), ("zone", ZONE)],
        )?
    } else {
        fields(
            vm,
            id,
            class,
            &[("dateTime", DATE_TIME), ("offset", OFFSET)],
        )?
    };
    let [date_time, offset, tail @ ..] = values.as_slice() else {
        return None;
    };
    let (date_id, date_class) = known_child(vm, date_time, DATE_TIME)?;
    let local = read_date_time(vm, date_id, date_class)?;
    let (offset_id, offset_class) = known_child(vm, offset, OFFSET)?;
    let offset = read_offset(vm, offset_id, offset_class)?;
    let zone = match (zoned, tail) {
        (false, []) => None,
        (true, [zone]) => {
            let zone_id = zone.object_id()?;
            // ZonedDateTime.toString omits brackets if and only if the
            // stored offset and stored zone have the same object identity.
            if zone_id == offset_id {
                None
            } else {
                let zone_class = vm.object_type(zone_id).ok()?;
                if vm.class_loader(zone_class).ok()? != 0 {
                    return None;
                }
                let zone_name = match vm.class_signature(zone_class).ok()?.as_str() {
                    OFFSET => {
                        let fixed = read_offset(vm, zone_id, zone_class)?;
                        if fixed != offset {
                            return None;
                        }
                        fixed
                    }
                    REGION => read_region(vm, zone_id, zone_class)?,
                    _ => return None,
                };
                Some(zone_name)
            }
        }
        _ => return None,
    };
    Some(format_zoned(local, &offset, zone.as_deref()))
}

fn read_offset(vm: &Vm, id: u64, class: u64) -> Option<String> {
    let values = fields(vm, id, class, &[("totalSeconds", "I")])?;
    let [Value::Int(seconds)] = values.as_slice() else {
        return None;
    };
    format_offset(*seconds)
}

/// StringReference.Value returns a whole string. Verify its exact immutable
/// backing layout and bounded length first, on both compact-string JDKs and
/// the older char[] layout, so an unusually long custom zone ID is not read.
fn read_region(vm: &Vm, id: u64, class: u64) -> Option<String> {
    let values = fields(vm, id, class, &[("id", STRING)])?;
    let [value] = values.as_slice() else {
        return None;
    };
    let (string_id, string_class) = known_child(vm, value, STRING)?;
    let metadata = vm.fields(string_class).ok()?;
    let value = metadata
        .iter()
        .find(|f| f.name == "value" && !f.is_static())?;
    let (array, coder, array_signature) = match value.signature.as_str() {
        "[B" => {
            let values = fields(
                vm,
                string_id,
                string_class,
                &[("value", "[B"), ("coder", "B")],
            )?;
            let [array, Value::Byte(coder)] = values.as_slice() else {
                return None;
            };
            (array.object_id()?, Some(*coder), "[B")
        }
        "[C" => {
            let values = fields(vm, string_id, string_class, &[("value", "[C")])?;
            let [array] = values.as_slice() else {
                return None;
            };
            (array.object_id()?, None, "[C")
        }
        _ => return None,
    };
    if vm.class_signature(vm.object_type(array).ok()?).ok()? != array_signature
        || !zone_storage_len_valid(vm.array_length(array).ok()?, coder)
    {
        return None;
    }
    let text = vm.string_value(string_id).ok()?;
    zone_region_id_valid(&text).then_some(text)
}

fn zone_storage_len_valid(len: i32, coder: Option<i8>) -> bool {
    match coder {
        None | Some(0) => (2..=MAX_ZONE_ID_LEN).contains(&len),
        Some(1) => (4..=MAX_ZONE_ID_LEN * 2).contains(&len) && len % 2 == 0,
        _ => false,
    }
}

fn read_date(vm: &Vm, id: u64, class: u64) -> Option<String> {
    let values = fields(
        vm,
        id,
        class,
        &[("year", "I"), ("month", "S"), ("day", "S")],
    )?;
    let [Value::Int(year), Value::Short(month), Value::Short(day)] = values.as_slice() else {
        return None;
    };
    format_date(*year, *month, *day)
}

fn read_time(vm: &Vm, id: u64, class: u64) -> Option<String> {
    let values = fields(
        vm,
        id,
        class,
        &[
            ("hour", "B"),
            ("minute", "B"),
            ("second", "B"),
            ("nano", "I"),
        ],
    )?;
    let [Value::Byte(hour), Value::Byte(minute), Value::Byte(second), Value::Int(nano)] =
        values.as_slice()
    else {
        return None;
    };
    format_time(*hour, *minute, *second, *nano)
}

fn format_date(year: i32, month: i16, day: i16) -> Option<String> {
    if !(-999_999_999..=999_999_999).contains(&year) {
        return None;
    }
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        _ => return None,
    };
    if !(1..=days).contains(&day) {
        return None;
    }
    let year_text = if year < 0 {
        format!("-{:04}", year.unsigned_abs())
    } else if year > 9999 {
        format!("+{year}")
    } else {
        format!("{year:04}")
    };
    Some(format!("{year_text}-{month:02}-{day:02}"))
}

fn format_time(hour: i8, minute: i8, second: i8, nano: i32) -> Option<String> {
    if !(0..=23).contains(&hour)
        || !(0..=59).contains(&minute)
        || !(0..=59).contains(&second)
        || !(0..=999_999_999).contains(&nano)
    {
        return None;
    }
    let mut text = format!("{hour:02}:{minute:02}");
    if second != 0 || nano != 0 {
        write!(text, ":{second:02}").ok()?;
    }
    if nano != 0 {
        if nano % 1_000_000 == 0 {
            write!(text, ".{:03}", nano / 1_000_000).ok()?;
        } else if nano % 1000 == 0 {
            write!(text, ".{:06}", nano / 1000).ok()?;
        } else {
            write!(text, ".{nano:09}").ok()?;
        }
    }
    Some(text)
}

fn format_offset(seconds: i32) -> Option<String> {
    if !(-64_800..=64_800).contains(&seconds) {
        return None;
    }
    if seconds == 0 {
        return Some("Z".to_owned());
    }
    let sign = if seconds < 0 { '-' } else { '+' };
    let magnitude = seconds.unsigned_abs();
    let hour = magnitude / 3600;
    let minute = (magnitude % 3600) / 60;
    let second = magnitude % 60;
    let mut text = format!("{sign}{hour:02}:{minute:02}");
    if second != 0 {
        write!(text, ":{second:02}").ok()?;
    }
    Some(text)
}

fn zone_region_id_valid(id: &str) -> bool {
    if !(2..=MAX_ZONE_ID_LEN as usize).contains(&id.len()) {
        return false;
    }
    if id.contains(':') {
        // Only UTC/GMT/UT region IDs with canonical fixed offsets contain
        // colons; ordinary ZoneRegion IDs follow the region-name grammar.
        let Some(rest) = ["UTC", "GMT", "UT"]
            .into_iter()
            .find_map(|p| id.strip_prefix(p))
        else {
            return false;
        };
        return canonical_offset_suffix(rest);
    }
    let mut bytes = id.bytes();
    bytes.next().is_some_and(|b| b.is_ascii_alphabetic())
        && bytes.all(|b| {
            b.is_ascii_alphanumeric() || matches!(b, b'/' | b'~' | b'.' | b'_' | b'+' | b'-')
        })
}

fn canonical_offset_suffix(text: &str) -> bool {
    let (sign, digits) = if let Some(value) = text.strip_prefix('+') {
        (1, value)
    } else if let Some(value) = text.strip_prefix('-') {
        (-1, value)
    } else {
        return false;
    };
    let mut parts = digits.split(':');
    let parse = |part: Option<&str>| {
        let part = part?;
        if part.len() != 2 || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        part.parse::<i32>().ok()
    };
    let Some(hour) = parse(parts.next()) else {
        return false;
    };
    let Some(minute) = parse(parts.next()) else {
        return false;
    };
    let second = if let Some(part) = parts.next() {
        let Some(second) = parse(Some(part)) else {
            return false;
        };
        second
    } else {
        0
    };
    if parts.next().is_some() || minute > 59 || second > 59 {
        return false;
    }
    format_offset(sign * (hour * 3600 + minute * 60 + second)).as_deref() == Some(text)
}

fn format_zoned(mut local: String, offset: &str, zone: Option<&str>) -> String {
    local.push_str(offset);
    if let Some(zone) = zone {
        local.push('[');
        local.push_str(zone);
        local.push(']');
    }
    local
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_zone_layout_values_are_rejected() {
        assert_eq!(format_offset(i32::MIN), None);
        assert_eq!(format_offset(64_801), None);
        assert_eq!(format_offset(-64_801), None);
        assert_eq!(format_offset(-1).as_deref(), Some("-00:00:01"));
        assert_eq!(format_offset(64_800).as_deref(), Some("+18:00"));
        assert!(zone_region_id_valid("America/New_York"));
        assert!(zone_region_id_valid("UTC"));
        assert!(zone_region_id_valid("GMT+05:30"));
        assert!(zone_region_id_valid("UT-03:02:01"));
        for invalid in [
            "",
            "A",
            "bad[zone]",
            "bad\nzone",
            "+00:00",
            "UTC+18:01",
            "GMT+0:01",
            "UT+01:00:00",
            "UTC+00:00",
            "America:New_York",
        ] {
            assert!(!zone_region_id_valid(invalid), "{invalid}");
        }
        assert!(!zone_region_id_valid(&"A".repeat(513)));
        assert!(zone_storage_len_valid(512, Some(0)));
        assert!(zone_storage_len_valid(1024, Some(1)));
        assert!(zone_storage_len_valid(512, None));
        assert!(!zone_storage_len_valid(513, Some(0)));
        assert!(!zone_storage_len_valid(1025, Some(1)));
        assert!(!zone_storage_len_valid(13, Some(1)));
        assert!(!zone_storage_len_valid(16, Some(2)));
        assert!(!zone_storage_len_valid(513, None));
    }

    #[test]
    fn invalid_local_date_time_layout_values_are_rejected() {
        for (year, month, day) in [
            (i32::MIN, 1, 1),
            (1_000_000_000, 1, 1),
            (2023, 2, 29),
            (-100, 2, 29),
            (1900, 2, 29),
            (2024, 4, 31),
            (2024, 0, 1),
            (2024, 13, 1),
            (2024, 1, 0),
            (2024, 1, 32),
        ] {
            assert_eq!(format_date(year, month, day), None);
        }
        assert_eq!(format_date(-400, 2, 29).as_deref(), Some("-0400-02-29"));
        for (hour, minute, second, nano) in [
            (24, 0, 0, 0),
            (-1, 0, 0, 0),
            (0, 60, 0, 0),
            (0, 0, 60, 0),
            (0, 0, 0, -1),
            (0, 0, 0, 1_000_000_000),
        ] {
            assert_eq!(format_time(hour, minute, second, nano), None);
        }
    }
}
