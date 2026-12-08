use serde_json::Value;

use super::{
    text::{self, Mode},
    Brightness, CustomResolution, Resolution, Setting, SettingKind,
};
use crate::{
    reply::{self, Object},
    Fault,
};

const BRIGHTNESS: &str = "screen_brightness";
const VERTICAL_SYNC: &str = "vertical_sync";
const MODE: &str = "resolution_mode";
const CUSTOM_WIDTH: &str = "resolution_width.custom";
const CUSTOM_HEIGHT: &str = "resolution_height.custom";
const CUSTOM_DPI: &str = "resolution_dpi.custom";

pub(crate) fn keys(kind: SettingKind) -> &'static [&'static str] {
    match kind {
        SettingKind::ScreenBrightness => &[BRIGHTNESS],
        SettingKind::VerticalSync => &[VERTICAL_SYNC],
        SettingKind::Resolution => &[MODE, CUSTOM_WIDTH, CUSTOM_HEIGHT, CUSTOM_DPI],
    }
}

pub(crate) fn pairs(setting: &Setting) -> Vec<(&'static str, String)> {
    match setting {
        Setting::ScreenBrightness(brightness) => {
            vec![(BRIGHTNESS, text::whole(brightness.percent().into()))]
        }
        Setting::VerticalSync(enabled) => vec![(VERTICAL_SYNC, text::flag(*enabled).to_owned())],
        Setting::Resolution(Resolution::Custom(custom)) => vec![
            (MODE, Mode::Custom.text().to_owned()),
            (CUSTOM_WIDTH, text::whole(custom.width().into())),
            (CUSTOM_HEIGHT, text::whole(custom.height().into())),
            (CUSTOM_DPI, text::whole(custom.dpi().into())),
        ],
        Setting::Resolution(preset) => vec![(MODE, mode(*preset).text().to_owned())],
    }
}

pub(crate) fn read(kind: SettingKind, values: &Object) -> Result<Setting, Fault> {
    match kind {
        SettingKind::ScreenBrightness => {
            let percent = whole(values, BRIGHTNESS)?;
            u8::try_from(percent)
                .ok()
                .and_then(Brightness::new)
                .map(Setting::ScreenBrightness)
                .ok_or_else(|| unrecognized(values, BRIGHTNESS))
        }
        SettingKind::VerticalSync => text::read_flag(value(values, VERTICAL_SYNC)?)
            .map(Setting::VerticalSync)
            .ok_or_else(|| unrecognized(values, VERTICAL_SYNC)),
        SettingKind::Resolution => resolution(values).map(Setting::Resolution),
    }
}

pub(crate) fn whole(values: &Object, key: &str) -> Result<u32, Fault> {
    text::read_whole(value(values, key)?).ok_or_else(|| unrecognized(values, key))
}

fn resolution(values: &Object) -> Result<Resolution, Fault> {
    match Mode::read(value(values, MODE)?) {
        Some(Mode::Tablet(size)) => Ok(Resolution::Tablet(size)),
        Some(Mode::Phone(size)) => Ok(Resolution::Phone(size)),
        Some(Mode::Widescreen(size)) => Ok(Resolution::Widescreen(size)),
        Some(Mode::Custom) => custom(values).map(Resolution::Custom),
        None => Err(unrecognized(values, MODE)),
    }
}

fn custom(values: &Object) -> Result<CustomResolution, Fault> {
    let dimension = |key| u16::try_from(whole(values, key)?).map_err(|_| unrecognized(values, key));
    let (width, height, dpi) = (
        dimension(CUSTOM_WIDTH)?,
        dimension(CUSTOM_HEIGHT)?,
        dimension(CUSTOM_DPI)?,
    );
    CustomResolution::new(width, height, dpi).ok_or_else(|| {
        reply::unrecognized(
            MODE,
            &Value::String(format!("custom {width}x{height}@{dpi}")),
            values,
        )
    })
}

fn mode(resolution: Resolution) -> Mode {
    match resolution {
        Resolution::Tablet(size) => Mode::Tablet(size),
        Resolution::Phone(size) => Mode::Phone(size),
        Resolution::Widescreen(size) => Mode::Widescreen(size),
        Resolution::Custom(_) => Mode::Custom,
    }
}

fn value<'a>(values: &'a Object, key: &str) -> Result<&'a str, Fault> {
    values.get(key).and_then(Value::as_str).ok_or_else(|| {
        reply::malformed(
            &format!("a reply without the text value {key}"),
            &Value::Object(values.clone()),
        )
    })
}

fn unrecognized(values: &Object, key: &str) -> Fault {
    reply::unrecognized(key, values.get(key).unwrap_or(&Value::Null), values)
}
