use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    reply::{self, Object},
    AllSlots, Data, Fault, Output, SlotIndex, Slots,
};

mod sealed {
    pub trait Sealed {}
    impl Sealed for crate::SlotIndex {}
    impl Sealed for crate::Slots {}
    impl Sealed for crate::AllSlots {}
}

pub type PerSlot<T> = BTreeMap<SlotIndex, Result<T, Fault>>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Every<T> {
    Slots(PerSlot<T>),
    OnlySlot(T),
}

pub trait Target: sealed::Sealed {
    type Each<T: Data>: Data;
    type Named<T: Data>: Data;

    fn selector(&self) -> String;

    fn slots(&self) -> Option<Vec<SlotIndex>>;

    fn each<T: Data>(
        &self,
        output: &Output,
        one: impl Fn(Object) -> Result<T, Fault>,
    ) -> Result<Self::Each<T>, Fault>;

    fn named<T: Data>(
        &self,
        output: &Output,
        index: fn(&T) -> SlotIndex,
        one: impl Fn(Object) -> Result<T, Fault>,
    ) -> Result<Self::Named<T>, Fault>;
}

impl Target for SlotIndex {
    type Each<T: Data> = T;
    type Named<T: Data> = T;

    fn selector(&self) -> String {
        self.to_string()
    }

    fn slots(&self) -> Option<Vec<SlotIndex>> {
        Some(vec![*self])
    }

    fn each<T: Data>(
        &self,
        output: &Output,
        one: impl Fn(Object) -> Result<T, Fault>,
    ) -> Result<T, Fault> {
        one(reply::whole(output)?)
    }

    fn named<T: Data>(
        &self,
        output: &Output,
        index: fn(&T) -> SlotIndex,
        one: impl Fn(Object) -> Result<T, Fault>,
    ) -> Result<T, Fault> {
        let value = one(reply::object(reply::json(output)?)?)?;
        reply::finished(output)?;
        about(*self, index, value)
    }
}

impl Target for Slots {
    type Each<T: Data> = PerSlot<T>;
    type Named<T: Data> = PerSlot<T>;

    fn selector(&self) -> String {
        self.iter()
            .map(SlotIndex::to_string)
            .collect::<Vec<_>>()
            .join(",")
    }

    fn slots(&self) -> Option<Vec<SlotIndex>> {
        Some(self.iter().copied().collect())
    }

    fn each<T: Data>(
        &self,
        output: &Output,
        one: impl Fn(Object) -> Result<T, Fault>,
    ) -> Result<PerSlot<T>, Fault> {
        listed(self, output, |object| {
            reply::status(&object)?;
            one(object)
        })
    }

    fn named<T: Data>(
        &self,
        output: &Output,
        index: fn(&T) -> SlotIndex,
        one: impl Fn(Object) -> Result<T, Fault>,
    ) -> Result<PerSlot<T>, Fault> {
        Ok(identified(listed(self, output, one)?, index))
    }
}

impl Target for AllSlots {
    type Each<T: Data> = Every<T>;
    type Named<T: Data> = PerSlot<T>;

    fn selector(&self) -> String {
        "all".to_owned()
    }

    fn slots(&self) -> Option<Vec<SlotIndex>> {
        None
    }

    fn each<T: Data>(
        &self,
        output: &Output,
        one: impl Fn(Object) -> Result<T, Fault>,
    ) -> Result<Every<T>, Fault> {
        let object = reply::object(reply::json(output)?)?;
        if reply::is_keyed(&object) {
            return reply::addressed(output, object, |inner| {
                reply::status(&inner)?;
                one(inner)
            })
            .map(Every::Slots);
        }
        reply::status(&object)?;
        reply::finished(output)?;
        one(object).map(Every::OnlySlot)
    }

    fn named<T: Data>(
        &self,
        output: &Output,
        index: fn(&T) -> SlotIndex,
        one: impl Fn(Object) -> Result<T, Fault>,
    ) -> Result<PerSlot<T>, Fault> {
        let object = reply::object(reply::json(output)?)?;
        if reply::is_keyed(&object) {
            return Ok(identified(reply::addressed(output, object, one)?, index));
        }
        let value = one(object)?;
        reply::finished(output)?;
        Ok(BTreeMap::from([(index(&value), Ok(value))]))
    }
}

fn identified<T>(answers: PerSlot<T>, index: fn(&T) -> SlotIndex) -> PerSlot<T> {
    answers
        .into_iter()
        .map(|(slot, answer)| (slot, answer.and_then(|value| about(slot, index, value))))
        .collect()
}

fn about<T>(requested: SlotIndex, index: fn(&T) -> SlotIndex, value: T) -> Result<T, Fault> {
    let answered = index(&value);
    if answered == requested {
        Ok(value)
    } else {
        Err(Fault::WrongSlot {
            requested,
            answered,
        })
    }
}

fn listed<T>(
    slots: &Slots,
    output: &Output,
    one: impl Fn(Object) -> Result<T, Fault>,
) -> Result<PerSlot<T>, Fault> {
    let object = reply::object(reply::json(output)?)?;
    if slots.rest.is_empty() {
        let answer = one(object);
        if answer.is_ok() {
            reply::finished(output)?;
        }
        return Ok(BTreeMap::from([(slots.first, answer)]));
    }
    reply::status(&object)?;
    let raw = Value::Object(object.clone());
    let requested: BTreeSet<SlotIndex> = slots.iter().copied().collect();
    let mut answers = reply::addressed(output, object, one)?;
    if answers.keys().any(|slot| !requested.contains(slot)) {
        return Err(reply::malformed(
            "an answer about a slot that was not requested",
            &raw,
        ));
    }
    Ok(requested
        .into_iter()
        .map(|slot| {
            let answer = answers.remove(&slot).unwrap_or(Err(Fault::Unanswered));
            (slot, answer)
        })
        .collect())
}
