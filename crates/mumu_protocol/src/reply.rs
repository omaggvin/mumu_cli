use std::collections::BTreeMap;

use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::{ErrorCode, Fault, Output, SlotIndex};

pub(crate) type Object = Map<String, Value>;

pub(crate) fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

pub(crate) fn json(output: &Output) -> Result<Value, Fault> {
    let text = text(&output.stdout);
    serde_json::from_str(&text).map_err(|error| Fault::Malformed {
        detail: error.to_string(),
        raw: text,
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
    accepted(&object)?;
    finished(output)?;
    Ok(object)
}

pub(crate) fn accepted(object: &Object) -> Result<(), Fault> {
    let code = ["errcode", "error_code"]
        .iter()
        .find_map(|key| object.get(*key));
    let Some(code) = code else {
        return Ok(());
    };
    let Some(code) = code.as_i64() else {
        return Err(unrecognized("errcode", code, object));
    };
    if code == 0 {
        return Ok(());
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
            field: "errcode".to_owned(),
            value: code.to_string(),
            raw: Value::Object(object.clone()).to_string(),
        }),
    }
}

pub(crate) type Keyed = BTreeMap<SlotIndex, Result<Object, Fault>>;

pub(crate) fn is_keyed(object: &Object) -> bool {
    object
        .iter()
        .all(|(key, value)| key.parse::<SlotIndex>().is_ok() && value.is_object())
}

pub(crate) fn keyed(output: &Output, object: Object) -> Result<Keyed, Fault> {
    let mut slots = Keyed::new();
    for (key, value) in object {
        let index = key
            .parse::<SlotIndex>()
            .map_err(|_| malformed("a slot key that is no index", &Value::String(key)))?;
        let answer = self::object(value).and_then(|inner| accepted(&inner).map(|()| inner));
        slots.insert(index, answer);
    }
    if slots.values().all(Result::is_ok) {
        finished(output)?;
    }
    Ok(slots)
}

pub(crate) fn addressed(output: &Output, object: Object) -> Result<Keyed, Fault> {
    let slots = keyed(output, object)?;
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
