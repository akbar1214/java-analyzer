//! Passive summaries for exact bootstrap StringBuilder and StringBuffer.

use crate::{
    bounded_text::{self, instance_field},
    jdwp::{Value, Vm},
    variables::quote,
};

pub(crate) fn supported(signature: &str) -> bool {
    matches!(
        signature,
        "Ljava/lang/StringBuilder;" | "Ljava/lang/StringBuffer;"
    )
}

/// Only trust the known direct superclass' fields and decode the live count.
/// In particular StringBuffer's toStringCache may describe older content and
/// is never used. Neither object is mutated or asked to invoke methods.
pub(crate) fn summary(vm: &Vm, id: u64, class: u64) -> Option<String> {
    if vm.class_loader(class).ok()? != 0 {
        return None;
    }
    let owner = vm.superclass(class).ok()??;
    if vm.class_signature(owner).ok()? != "Ljava/lang/AbstractStringBuilder;"
        || vm.class_loader(owner).ok()? != 0
    {
        return None;
    }
    let fields = vm.fields(owner).ok()?;
    let count = instance_field(&fields, "count", "I")?;
    let (array, coder, count) = if let Some(value) = instance_field(&fields, "value", "[C") {
        let values = vm.object_values(id, &[value, count]).ok()?;
        let [value, Value::Int(count)] = values.as_slice() else {
            return None;
        };
        (value.object_id()?, None, *count)
    } else {
        let value = instance_field(&fields, "value", "[B")?;
        let coder = instance_field(&fields, "coder", "B")?;
        let values = vm.object_values(id, &[value, coder, count]).ok()?;
        let [value, Value::Byte(coder @ (0 | 1)), Value::Int(count)] = values.as_slice() else {
            return None;
        };
        (value.object_id()?, Some(*coder), *count)
    };
    bounded_text::read(vm, array, coder, Some(count)).map(|text| quote(&text))
}
