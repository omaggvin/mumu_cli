use serde::{Deserialize, Serialize};

use super::{Brightness, CustomResolution};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, thiserror::Error)]
#[error("value outside the accepted range")]
pub struct OutOfRange;

#[derive(Serialize, Deserialize)]
pub(crate) struct Dimensions {
    width: u16,
    height: u16,
    dpi: u16,
}

impl TryFrom<u8> for Brightness {
    type Error = OutOfRange;

    fn try_from(percent: u8) -> Result<Self, OutOfRange> {
        Brightness::new(percent).ok_or(OutOfRange)
    }
}

impl From<Brightness> for u8 {
    fn from(brightness: Brightness) -> u8 {
        brightness.percent()
    }
}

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
