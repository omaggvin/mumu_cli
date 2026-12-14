use serde::{Deserialize, Serialize};
use vstd::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Structural, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[verus_verify(external_derive(Serialize), external_derive(Deserialize))]
pub enum Size {
    VeryLarge,
    Large,
    Medium,
    Small,
}

verus! {

#[derive(Clone, Copy, PartialEq, Eq, Structural)]
pub enum Mode {
    Tablet(Size),
    Phone(Size),
    Widescreen(Size),
    Custom,
}

pub open spec fn mode_text(mode: Mode) -> Seq<char> {
    match mode {
        Mode::Tablet(Size::VeryLarge) => "tablet.0"@,
        Mode::Tablet(Size::Large) => "tablet.1"@,
        Mode::Tablet(Size::Medium) => "tablet.2"@,
        Mode::Tablet(Size::Small) => "tablet.3"@,
        Mode::Phone(Size::VeryLarge) => "phone.0"@,
        Mode::Phone(Size::Large) => "phone.1"@,
        Mode::Phone(Size::Medium) => "phone.2"@,
        Mode::Phone(Size::Small) => "phone.3"@,
        Mode::Widescreen(Size::VeryLarge) => "widescreen.0"@,
        Mode::Widescreen(Size::Large) => "widescreen.1"@,
        Mode::Widescreen(Size::Medium) => "widescreen.2"@,
        Mode::Widescreen(Size::Small) => "widescreen.3"@,
        Mode::Custom => "custom"@,
    }
}

impl Mode {
    pub fn read(text: &str) -> (mode: Option<Mode>)
        ensures
            match mode {
                Some(mode) => text@ == mode_text(mode),
                None => forall|mode: Mode| text@ != mode_text(mode),
            },
    {
        let sizes = [Size::VeryLarge, Size::Large, Size::Medium, Size::Small];
        let mut i = 0;
        while i < 4
            invariant
                sizes@ == seq![Size::VeryLarge, Size::Large, Size::Medium, Size::Small],
                i <= 4,
                forall|j: int|
                    0 <= j < i ==> {
                        &&& text@ != mode_text(Mode::Tablet(#[trigger] sizes@[j]))
                        &&& text@ != mode_text(Mode::Phone(sizes@[j]))
                        &&& text@ != mode_text(Mode::Widescreen(sizes@[j]))
                    },
            decreases 4 - i,
        {
            let size = sizes[i];
            if text == Mode::Tablet(size).text() {
                return Some(Mode::Tablet(size));
            }
            if text == Mode::Phone(size).text() {
                return Some(Mode::Phone(size));
            }
            if text == Mode::Widescreen(size).text() {
                return Some(Mode::Widescreen(size));
            }
            i += 1;
        }
        if text == Mode::Custom.text() {
            return Some(Mode::Custom);
        }
        proof {
            assert forall|mode: Mode| text@ != mode_text(mode) by {
                match mode {
                    Mode::Tablet(size) | Mode::Phone(size) | Mode::Widescreen(size) => {
                        let j: int = match size {
                            Size::VeryLarge => 0,
                            Size::Large => 1,
                            Size::Medium => 2,
                            Size::Small => 3,
                        };
                        assert(sizes@[j] == size);
                    },
                    Mode::Custom => {},
                }
            }
        }
        None
    }
}

pub proof fn mode_text_is_unique(a: Mode, b: Mode)
    ensures
        mode_text(a) == mode_text(b) ==> a == b,
{
}

}

#[verus_verify]
impl Mode {
    #[verus_spec(text => ensures text@ == mode_text(self))]
    pub fn text(self) -> &'static str {
        match self {
            Mode::Tablet(Size::VeryLarge) => "tablet.0",
            Mode::Tablet(Size::Large) => "tablet.1",
            Mode::Tablet(Size::Medium) => "tablet.2",
            Mode::Tablet(Size::Small) => "tablet.3",
            Mode::Phone(Size::VeryLarge) => "phone.0",
            Mode::Phone(Size::Large) => "phone.1",
            Mode::Phone(Size::Medium) => "phone.2",
            Mode::Phone(Size::Small) => "phone.3",
            Mode::Widescreen(Size::VeryLarge) => "widescreen.0",
            Mode::Widescreen(Size::Large) => "widescreen.1",
            Mode::Widescreen(Size::Medium) => "widescreen.2",
            Mode::Widescreen(Size::Small) => "widescreen.3",
            Mode::Custom => "custom",
        }
    }
}
