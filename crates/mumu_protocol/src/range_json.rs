use serde::{Deserialize, Serialize};

use crate::range::{Brightness, CpuCap, CustomResolution, FrameRate, LowFrameRateLimit};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, thiserror::Error)]
#[error("value outside the accepted range")]
pub struct OutOfRange;

#[derive(Serialize, Deserialize)]
pub(crate) struct Dimensions {
    width: u16,
    height: u16,
    dpi: u16,
}

macro_rules! number {
    ($ranged:ty, $number:ty, $get:ident) => {
        impl TryFrom<$number> for $ranged {
            type Error = OutOfRange;

            fn try_from(number: $number) -> Result<Self, OutOfRange> {
                <$ranged>::new(number).ok_or(OutOfRange)
            }
        }

        impl From<$ranged> for $number {
            fn from(ranged: $ranged) -> $number {
                ranged.$get()
            }
        }
    };
}

number!(Brightness, u8, percent);
number!(FrameRate, u32, per_second);
number!(LowFrameRateLimit, u8, per_second);
number!(CpuCap, u8, percent);

impl TryFrom<Dimensions> for CustomResolution {
    type Error = OutOfRange;

    fn try_from(dimensions: Dimensions) -> Result<Self, OutOfRange> {
        CustomResolution::new(dimensions.width, dimensions.height, dimensions.dpi).ok_or(OutOfRange)
    }
}

impl From<CustomResolution> for Dimensions {
    fn from(resolution: CustomResolution) -> Dimensions {
        Dimensions {
            width: resolution.width(),
            height: resolution.height(),
            dpi: resolution.dpi(),
        }
    }
}
