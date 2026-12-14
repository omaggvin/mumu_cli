use serde::{Deserialize, Serialize};
use vstd::prelude::*;

use crate::range_json::Dimensions;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Structural, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
#[verus_verify(external_derive(Serialize), external_derive(Deserialize))]
pub struct Brightness(u8);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Structural, Serialize, Deserialize)]
#[serde(try_from = "Dimensions", into = "Dimensions")]
#[verus_verify(external_derive(Serialize), external_derive(Deserialize))]
pub struct CustomResolution {
    width: u16,
    height: u16,
    dpi: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Structural, Serialize, Deserialize)]
#[serde(try_from = "u32", into = "u32")]
#[verus_verify(external_derive(Serialize), external_derive(Deserialize))]
pub struct FrameRate(u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Structural, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
#[verus_verify(external_derive(Serialize), external_derive(Deserialize))]
pub struct LowFrameRateLimit(u8);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Structural, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
#[verus_verify(external_derive(Serialize), external_derive(Deserialize))]
pub struct CpuCap(u8);

verus! {

impl Brightness {
    pub closed spec fn value(self) -> u8 {
        self.0
    }

    #[verifier::type_invariant]
    spec fn within_range(self) -> bool {
        self.0 <= 100
    }
}

impl CustomResolution {
    pub closed spec fn value(self) -> (u16, u16, u16) {
        (self.width, self.height, self.dpi)
    }

    #[verifier::type_invariant]
    spec fn within_limits(self) -> bool {
        &&& 380 <= self.width <= 4096
        &&& 380 <= self.height <= 4096
        &&& 10 <= self.dpi <= 960
    }
}

impl FrameRate {
    pub closed spec fn value(self) -> u32 {
        self.0
    }

    #[verifier::type_invariant]
    spec fn within_range(self) -> bool {
        self.0 <= 2147483647
    }
}

impl LowFrameRateLimit {
    pub closed spec fn value(self) -> u8 {
        self.0
    }

    #[verifier::type_invariant]
    spec fn on_a_step(self) -> bool {
        5 <= self.0 <= 60 && self.0 % 5 == 0
    }
}

impl CpuCap {
    pub closed spec fn value(self) -> u8 {
        self.0
    }

    #[verifier::type_invariant]
    spec fn within_range(self) -> bool {
        1 <= self.0 <= 100
    }
}

}

#[verus_verify]
impl Brightness {
    #[verus_spec(made => ensures
        made.is_some() <==> percent <= 100,
        made.is_some() ==> made.unwrap().value() == percent)]
    pub fn new(percent: u8) -> Option<Self> {
        if percent <= 100 {
            Some(Brightness(percent))
        } else {
            None
        }
    }

    #[verus_spec(percent => ensures percent <= 100, percent == self.value())]
    pub fn percent(&self) -> u8 {
        proof! {
            use_type_invariant(self);
        }
        self.0
    }
}

#[verus_verify]
impl CustomResolution {
    #[verus_spec(made => ensures
        made.is_some() <==>
            (380 <= width <= 4096 && 380 <= height <= 4096 && 10 <= dpi <= 960),
        made.is_some() ==> made.unwrap().value() == (width, height, dpi))]
    pub fn new(width: u16, height: u16, dpi: u16) -> Option<Self> {
        if 380 <= width
            && width <= 4096
            && 380 <= height
            && height <= 4096
            && 10 <= dpi
            && dpi <= 960
        {
            Some(CustomResolution { width, height, dpi })
        } else {
            None
        }
    }

    #[verus_spec(width => ensures 380 <= width <= 4096, width == self.value().0)]
    pub fn width(&self) -> u16 {
        proof! {
            use_type_invariant(self);
        }
        self.width
    }

    #[verus_spec(height => ensures 380 <= height <= 4096, height == self.value().1)]
    pub fn height(&self) -> u16 {
        proof! {
            use_type_invariant(self);
        }
        self.height
    }

    #[verus_spec(dpi => ensures 10 <= dpi <= 960, dpi == self.value().2)]
    pub fn dpi(&self) -> u16 {
        proof! {
            use_type_invariant(self);
        }
        self.dpi
    }
}

#[verus_verify]
impl FrameRate {
    #[verus_spec(made => ensures
        made.is_some() <==> per_second <= 2147483647,
        made.is_some() ==> made.unwrap().value() == per_second)]
    pub fn new(per_second: u32) -> Option<Self> {
        if per_second <= 2147483647 {
            Some(FrameRate(per_second))
        } else {
            None
        }
    }

    #[verus_spec(per_second => ensures per_second <= 2147483647, per_second == self.value())]
    pub fn per_second(&self) -> u32 {
        proof! {
            use_type_invariant(self);
        }
        self.0
    }
}

#[verus_verify]
impl LowFrameRateLimit {
    #[verus_spec(made => ensures
        made.is_some() <==> (5 <= per_second <= 60 && per_second % 5 == 0),
        made.is_some() ==> made.unwrap().value() == per_second)]
    pub fn new(per_second: u8) -> Option<Self> {
        if 5 <= per_second && per_second <= 60 && per_second % 5 == 0 {
            Some(LowFrameRateLimit(per_second))
        } else {
            None
        }
    }

    #[verus_spec(per_second => ensures
        5 <= per_second <= 60,
        per_second % 5 == 0,
        per_second == self.value())]
    pub fn per_second(&self) -> u8 {
        proof! {
            use_type_invariant(self);
        }
        self.0
    }
}

#[verus_verify]
impl CpuCap {
    #[verus_spec(made => ensures
        made.is_some() <==> 1 <= percent <= 100,
        made.is_some() ==> made.unwrap().value() == percent)]
    pub fn new(percent: u8) -> Option<Self> {
        if 1 <= percent && percent <= 100 {
            Some(CpuCap(percent))
        } else {
            None
        }
    }

    #[verus_spec(percent => ensures 1 <= percent <= 100, percent == self.value())]
    pub fn percent(&self) -> u8 {
        proof! {
            use_type_invariant(self);
        }
        self.0
    }
}
