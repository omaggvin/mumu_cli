use serde::{Deserialize, Serialize};
use vstd::prelude::*;

use super::json::Dimensions;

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
#[serde(rename_all = "snake_case")]
#[verus_verify(external_derive(Serialize), external_derive(Deserialize))]
pub enum Size {
    VeryLarge,
    Large,
    Medium,
    Small,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Structural, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[verus_verify(external_derive(Serialize), external_derive(Deserialize))]
pub enum Resolution {
    Tablet(Size),
    Phone(Size),
    Widescreen(Size),
    Custom(CustomResolution),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Structural, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[verus_verify(external_derive(Serialize), external_derive(Deserialize))]
pub enum Setting {
    ScreenBrightness(Brightness),
    VerticalSync(bool),
    Resolution(Resolution),
}

verus! {

impl Brightness {
    #[verifier::type_invariant]
    spec fn within_range(self) -> bool {
        self.0 <= 100
    }
}

impl CustomResolution {
    #[verifier::type_invariant]
    spec fn within_limits(self) -> bool {
        &&& 380 <= self.width <= 4096
        &&& 380 <= self.height <= 4096
        &&& 10 <= self.dpi <= 960
    }
}

pub fn confirm(requested: &[Setting], stored: &[Setting]) -> (same: bool)
    ensures
        same <==> requested@ == stored@,
{
    if requested.len() != stored.len() {
        return false;
    }
    let mut i = 0;
    while i < requested.len()
        invariant
            i <= requested.len(),
            requested.len() == stored.len(),
            forall|j: int| 0 <= j < i ==> requested@[j] == stored@[j],
        decreases requested.len() - i,
    {
        if requested[i] != stored[i] {
            return false;
        }
        i += 1;
    }
    assert(requested@ =~= stored@);
    true
}

}

#[verus_verify]
impl Brightness {
    #[verus_spec(made => ensures made.is_some() <==> percent <= 100)]
    pub fn new(percent: u8) -> Option<Self> {
        if percent <= 100 {
            Some(Brightness(percent))
        } else {
            None
        }
    }

    #[verus_spec(percent => ensures percent <= 100)]
    pub fn percent(&self) -> u8 {
        proof! {
            use_type_invariant(self);
        }
        self.0
    }
}

#[verus_verify]
impl CustomResolution {
    #[verus_spec(made => ensures made.is_some() <==>
        (380 <= width <= 4096 && 380 <= height <= 4096 && 10 <= dpi <= 960))]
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

    #[verus_spec(width => ensures 380 <= width <= 4096)]
    pub fn width(&self) -> u16 {
        proof! {
            use_type_invariant(self);
        }
        self.width
    }

    #[verus_spec(height => ensures 380 <= height <= 4096)]
    pub fn height(&self) -> u16 {
        proof! {
            use_type_invariant(self);
        }
        self.height
    }

    #[verus_spec(dpi => ensures 10 <= dpi <= 960)]
    pub fn dpi(&self) -> u16 {
        proof! {
            use_type_invariant(self);
        }
        self.dpi
    }
}
