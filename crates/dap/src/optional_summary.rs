//! Passive summaries for exact bootstrap java.util.Optional instances.

use crate::{
    bounded_text::{self, instance_field},
    jdwp::{tag, Value, Vm},
    variables::{primitive_display, quote},
};

pub(crate) const SIGNATURE: &str = "Ljava/util/Optional;";
/// An unrecognized Optional layout retains the ordinary object label. A
/// non-null reference to an unfamiliar type is still known to be present.
pub(crate) fn summary(vm: &Vm, id: u64, class: u64) -> Option<String> {
    if vm.class_loader(class).ok()? != 0 {
        return None;
    }
    let fields = vm.fields(class).ok()?;
    let field = instance_field(&fields, "value", "Ljava/lang/Object;")?;
    match vm.object_values(id, &[field]).ok()?.as_slice() {
        [Value::Object { id: 0, .. }] => Some("empty".to_owned()),
        [Value::Object { id, .. }] => Some(match held_value(vm, *id) {
            Some(text) => format!("present={text}"),
            None => "present".to_owned(),
        }),
        _ => None,
    }
}

/// Never use arbitrary toString(), recursively describe a contained object, or
/// trust an application-defined class with a similarly named primitive field.
fn held_value(vm: &Vm, id: u64) -> Option<String> {
    let class = vm.object_type(id).ok()?;
    let signature = vm.class_signature(class).ok()?;
    let expected = match signature.as_str() {
        "Ljava/lang/Byte;" => ("B", tag::BYTE),
        "Ljava/lang/Short;" => ("S", tag::SHORT),
        "Ljava/lang/Character;" => ("C", tag::CHAR),
        "Ljava/lang/Integer;" => ("I", tag::INT),
        "Ljava/lang/Long;" => ("J", tag::LONG),
        "Ljava/lang/Float;" => ("F", tag::FLOAT),
        "Ljava/lang/Double;" => ("D", tag::DOUBLE),
        "Ljava/lang/Boolean;" => ("Z", tag::BOOLEAN),
        "Ljava/lang/String;" => {
            if vm.class_loader(class).ok()? != 0 {
                return None;
            }
            return Some(quote(&bounded_string(vm, id, class)?));
        }
        _ => return None,
    };
    if vm.class_loader(class).ok()? != 0 {
        return None;
    }
    let fields = vm.fields(class).ok()?;
    let field = instance_field(&fields, "value", expected.0)?;
    let values = vm.object_values(id, &[field]).ok()?;
    let [value] = values.as_slice() else {
        return None;
    };
    if value.tag() != expected.1 {
        return None;
    }
    primitive_display(value).map(|(text, _)| text)
}

/// Recognize the OpenJDK char[] and compact-string layouts. Decode only a
/// bounded backing array rather than fetching arbitrarily large target strings.
/// Ill-formed UTF-16 is not silently replaced with a different displayed value.
fn bounded_string(vm: &Vm, id: u64, class: u64) -> Option<String> {
    let fields = vm.fields(class).ok()?;
    // These fields would indicate a layout using a slice of the backing array.
    if fields
        .iter()
        .any(|f| !f.is_static() && matches!(f.name.as_str(), "offset" | "count"))
    {
        return None;
    }
    let (array, coder) = if let Some(value) = instance_field(&fields, "value", "[C") {
        let values = vm.object_values(id, &[value]).ok()?;
        let [value] = values.as_slice() else {
            return None;
        };
        (value.object_id()?, None)
    } else {
        let value = instance_field(&fields, "value", "[B")?;
        let coder = instance_field(&fields, "coder", "B")?;
        let values = vm.object_values(id, &[value, coder]).ok()?;
        let [value, Value::Byte(coder @ (0 | 1))] = values.as_slice() else {
            return None;
        };
        (value.object_id()?, Some(*coder))
    };
    bounded_text::read(vm, array, coder, None)
}
