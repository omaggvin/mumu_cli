use std::str::FromStr;

use serde_json::Value;

use super::{mode::Mode, Brightness, CustomResolution, Resolution, Setting, SettingKind};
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
            vec![(BRIGHTNESS, brightness.percent().to_string())]
        }
        Setting::VerticalSync(enabled) => vec![(VERTICAL_SYNC, enabled.to_string())],
        Setting::Resolution(Resolution::Custom(custom)) => vec![
            (MODE, Mode::Custom.text().to_owned()),
            (CUSTOM_WIDTH, custom.width().to_string()),
            (CUSTOM_HEIGHT, custom.height().to_string()),
            (CUSTOM_DPI, custom.dpi().to_string()),
        ],
        Setting::Resolution(preset) => vec![(MODE, mode(*preset).text().to_owned())],
    }
}

pub(crate) fn read(kind: SettingKind, values: &Object) -> Result<Setting, Fault> {
    match kind {
        SettingKind::ScreenBrightness => Brightness::new(whole(values, BRIGHTNESS)?)
            .map(Setting::ScreenBrightness)
            .ok_or_else(|| unrecognized(values, BRIGHTNESS)),
        SettingKind::VerticalSync => value(values, VERTICAL_SYNC)?
            .parse()
            .map(Setting::VerticalSync)
            .map_err(|_| unrecognized(values, VERTICAL_SYNC)),
        SettingKind::Resolution => resolution(values).map(Setting::Resolution),
    }
}

pub(crate) fn whole<N: FromStr>(values: &Object, key: &str) -> Result<N, Fault> {
    let text = value(values, key)?;
    let (integer, fraction) = text.split_once('.').unwrap_or((text, ""));
    integer
        .parse()
        .ok()
        .filter(|_| fraction.bytes().all(|digit| digit == b'0'))
        .ok_or_else(|| unrecognized(values, key))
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
    let (width, height, dpi) = (
        whole(values, CUSTOM_WIDTH)?,
        whole(values, CUSTOM_HEIGHT)?,
        whole(values, CUSTOM_DPI)?,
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
