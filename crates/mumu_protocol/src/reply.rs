use std::collections::BTreeMap;

use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::{Accepted, ErrorCode, Fault, Output, PerSlot, SlotIndex};

pub(crate) type Object = Map<String, Value>;

pub(crate) fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

pub(crate) fn json(output: &Output) -> Result<Value, Fault> {
    if output.exit_code.is_none() {
        return Err(exit(output));
    }
    serde_json::from_slice(&output.stdout).map_err(|error| Fault::Malformed {
        detail: error.to_string(),
        raw: text(&output.stdout),
    })
}

pub(crate) fn object(value: Value) -> Result<Object, Fault> {
    match value {
        Value::Object(object) => Ok(object),
        other => Err(malformed("expected a JSON object", &other)),
    }
}

pub(crate) fn exit(output: &Output) -> Fault {
    Fault::Exit {
        code: output.exit_code,
        stdout: text(&output.stdout),
        stderr: text(&output.stderr),
    }
}

pub(crate) fn finished(output: &Output) -> Result<(), Fault> {
    if output.exit_code == Some(0) {
        Ok(())
    } else {
        Err(exit(output))
    }
}

pub(crate) fn whole(output: &Output) -> Result<Object, Fault> {
    let object = object(json(output)?)?;
    status(&object)?;
    finished(output)?;
    Ok(object)
}

pub(crate) fn acknowledgment(object: Object) -> Result<Accepted, Fault> {
    status(&object)?.ok_or_else(|| malformed("missing acknowledgment", &Value::Object(object)))
}

pub(crate) fn status(object: &Object) -> Result<Option<Accepted>, Fault> {
    let (field, code) = match (object.get("errcode"), object.get("error_code")) {
        (Some(a), Some(b)) if a != b => {
            return Err(malformed(
                "conflicting status codes",
                &Value::Object(object.clone()),
            ));
        }
        (Some(code), _) => ("errcode", code),
        (_, Some(code)) => ("error_code", code),
        _ => return Ok(None),
    };
    let Some(code) = code.as_i64() else {
        return Err(unrecognized(field, code, object));
    };
    if code == 0 {
        return Ok(Some(Accepted));
    }
    let message = ["errmsg", "error_msg"]
        .iter()
        .find_map(|key| object.get(*key))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    match ErrorCode::from_wire(code) {
        Some(code) => Err(Fault::Manager { code, message }),
        None => Err(Fault::Unrecognized {
            field: field.to_owned(),
            value: code.to_string(),
            raw: Value::Object(object.clone()).to_string(),
        }),
    }
}

pub(crate) fn is_keyed(object: &Object) -> bool {
    object
        .iter()
        .all(|(key, value)| key.parse::<SlotIndex>().is_ok() && value.is_object())
}

pub(crate) fn keyed<T>(
    output: &Output,
    object: Object,
    one: impl Fn(Object) -> Result<T, Fault>,
) -> Result<PerSlot<T>, Fault> {
    let mut slots = BTreeMap::new();
    for (key, value) in object {
        let Ok(index) = key.parse::<SlotIndex>() else {
            return Err(malformed("invalid slot index", &Value::String(key)));
        };
        let answer = self::object(value).and_then(&one);
        if slots.insert(index, answer).is_some() {
            return Err(malformed(
                &format!("multiple answers for slot {index}"),
                &Value::String(key),
            ));
        }
    }
    if slots.values().all(Result::is_ok) {
        finished(output)?;
    }
    Ok(slots)
}

pub(crate) fn addressed<T>(
    output: &Output,
    object: Object,
    one: impl Fn(Object) -> Result<T, Fault>,
) -> Result<PerSlot<T>, Fault> {
    let slots = keyed(output, object, one)?;
    if output.exit_code == Some(0) {
        return Ok(slots);
    }
    Err(Fault::Refused {
        slots: slots
            .into_iter()
            .filter_map(|(slot, answer)| answer.err().map(|fault| (slot, fault)))
            .collect(),
    })
}

pub(crate) fn parsed<T: DeserializeOwned>(object: Object) -> Result<T, Fault> {
    let value = Value::Object(object);
    T::deserialize(&value).map_err(|error| Fault::Malformed {
        detail: error.to_string(),
        raw: value.to_string(),
    })
}

pub(crate) fn malformed(detail: &str, raw: &Value) -> Fault {
    Fault::Malformed {
        detail: detail.to_owned(),
        raw: raw.to_string(),
    }
}

pub(crate) fn unrecognized(field: &str, value: &Value, raw: &Object) -> Fault {
    Fault::Unrecognized {
        field: field.to_owned(),
        value: match value {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        },
        raw: Value::Object(raw.clone()).to_string(),
    }
}
