use std::collections::BTreeMap;

use serde_json::Value;

use crate::{
    reply::{self, Object},
    AllSlots, Data, Fault, SlotIndex, Slots,
};

mod sealed {
    pub trait Sealed {}
    impl Sealed for crate::SlotIndex {}
    impl Sealed for crate::Slots {}
    impl Sealed for crate::AllSlots {}
}

pub trait Target: sealed::Sealed {
    type Reply<T: Data>: Data;

    fn selector(&self) -> String;

    fn gather<T: Data>(
        &self,
        reply: Value,
        locate: fn(&T) -> Option<SlotIndex>,
        one: impl Fn(Object) -> Result<T, Fault>,
    ) -> Result<Self::Reply<T>, Fault>;
}

impl Target for SlotIndex {
    type Reply<T: Data> = T;

    fn selector(&self) -> String {
        self.to_string()
    }

    fn gather<T: Data>(
        &self,
        reply: Value,
        _locate: fn(&T) -> Option<SlotIndex>,
        one: impl Fn(Object) -> Result<T, Fault>,
    ) -> Result<T, Fault> {
        let object = reply::object(reply)?;
        reply::accepted(&object)?;
        one(object)
    }
}

impl Target for Slots {
    type Reply<T: Data> = BTreeMap<SlotIndex, Result<T, Fault>>;

    fn selector(&self) -> String {
        self.iter()
            .map(SlotIndex::to_string)
            .collect::<Vec<_>>()
            .join(",")
    }

    fn gather<T: Data>(
        &self,
        reply: Value,
        _locate: fn(&T) -> Option<SlotIndex>,
        one: impl Fn(Object) -> Result<T, Fault>,
    ) -> Result<Self::Reply<T>, Fault> {
        let object = reply::object(reply)?;
        if self.rest.is_empty() {
            return Ok(BTreeMap::from([(self.first, slot(object, &one))]));
        }
        keyed(object, &one)
    }
}

impl Target for AllSlots {
    type Reply<T: Data> = BTreeMap<SlotIndex, Result<T, Fault>>;

    fn selector(&self) -> String {
        "all".to_owned()
    }

    fn gather<T: Data>(
        &self,
        reply: Value,
        locate: fn(&T) -> Option<SlotIndex>,
        one: impl Fn(Object) -> Result<T, Fault>,
    ) -> Result<Self::Reply<T>, Fault> {
        let object = reply::object(reply)?;
        if is_keyed(&object) {
            return keyed(object, &one);
        }
        reply::accepted(&object)?;
        let raw = Value::Object(object.clone());
        let value = one(object)?;
        let index = locate(&value)
            .ok_or_else(|| reply::malformed("a single-slot reply that names no slot", &raw))?;
        Ok(BTreeMap::from([(index, Ok(value))]))
    }
}

fn is_keyed(object: &Object) -> bool {
    !object.is_empty()
        && object
            .iter()
            .all(|(key, value)| key.parse::<SlotIndex>().is_ok() && value.is_object())
}

fn slot<T>(object: Object, one: &impl Fn(Object) -> Result<T, Fault>) -> Result<T, Fault> {
    reply::accepted(&object)?;
    one(object)
}

fn keyed<T>(
    object: Object,
    one: &impl Fn(Object) -> Result<T, Fault>,
) -> Result<BTreeMap<SlotIndex, Result<T, Fault>>, Fault> {
    reply::accepted(&object)?;
    let mut slots = BTreeMap::new();
    for (key, value) in object {
        let index = key
            .parse::<SlotIndex>()
            .map_err(|_| reply::malformed("a slot key that is no index", &Value::String(key)))?;
        slots.insert(
            index,
            reply::object(value).and_then(|inner| slot(inner, one)),
        );
    }
    Ok(slots)
}
