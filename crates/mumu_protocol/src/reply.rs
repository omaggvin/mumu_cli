use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::{ErrorCode, Fault, Output};

pub(crate) type Object = Map<String, Value>;

pub(crate) fn json(output: &Output) -> Result<Value, Fault> {
    let text = String::from_utf8_lossy(&output.stdout);
    serde_json::from_str(&text).map_err(|error| Fault::Malformed {
        detail: error.to_string(),
        raw: text.into_owned(),
    })
}

pub(crate) fn object(value: Value) -> Result<Object, Fault> {
    match value {
        Value::Object(object) => Ok(object),
        other => Err(malformed("expected a JSON object", &other)),
    }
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
