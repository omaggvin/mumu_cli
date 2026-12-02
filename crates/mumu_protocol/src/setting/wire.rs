use serde_json::Value;

use super::{Brightness, CustomResolution, Resolution, Setting, SettingKind, Size};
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
        Setting::Resolution(Resolution::Tablet(size)) => vec![(MODE, preset("tablet", *size))],
        Setting::Resolution(Resolution::Phone(size)) => vec![(MODE, preset("phone", *size))],
        Setting::Resolution(Resolution::Widescreen(size)) => {
            vec![(MODE, preset("widescreen", *size))]
        }
        Setting::Resolution(Resolution::Custom(custom)) => vec![
            (MODE, "custom".to_owned()),
            (CUSTOM_WIDTH, whole(custom.width())),
            (CUSTOM_HEIGHT, whole(custom.height())),
            (CUSTOM_DPI, whole(custom.dpi())),
        ],
    }
}

pub(crate) fn read(kind: SettingKind, values: &Object) -> Result<Setting, Fault> {
    match kind {
        SettingKind::ScreenBrightness => {
            let text = text(values, BRIGHTNESS)?;
            text.parse()
                .ok()
                .and_then(Brightness::new)
                .map(Setting::ScreenBrightness)
                .ok_or_else(|| unrecognized(values, BRIGHTNESS, text))
        }
        SettingKind::VerticalSync => {
            let text = text(values, VERTICAL_SYNC)?;
            text.parse()
                .map(Setting::VerticalSync)
                .map_err(|_| unrecognized(values, VERTICAL_SYNC, text))
        }
        SettingKind::Resolution => resolution(values).map(Setting::Resolution),
    }
}

pub(crate) fn number(values: &Object, key: &str) -> Result<u32, Fault> {
    let text = text(values, key)?;
    let (integer, fraction) = text.split_once('.').unwrap_or((text, ""));
    integer
        .parse()
        .ok()
        .filter(|_| fraction.bytes().all(|digit| digit == b'0'))
        .ok_or_else(|| unrecognized(values, key, text))
}

fn resolution(values: &Object) -> Result<Resolution, Fault> {
    let mode = text(values, MODE)?;
    if mode == "custom" {
        let dimension = |key| {
            let value = number(values, key)?;
            u16::try_from(value).map_err(|_| unrecognized(values, key, &value.to_string()))
        };
        let (width, height, dpi) = (
            dimension(CUSTOM_WIDTH)?,
            dimension(CUSTOM_HEIGHT)?,
            dimension(CUSTOM_DPI)?,
        );
        return CustomResolution::new(width, height, dpi)
            .map(Resolution::Custom)
            .ok_or_else(|| unrecognized(values, MODE, &format!("custom {width}x{height}@{dpi}")));
    }
    let size = |position| {
        Some(match position {
            "0" => Size::VeryLarge,
            "1" => Size::Large,
            "2" => Size::Medium,
            "3" => Size::Small,
            _ => return None,
        })
    };
    mode.split_once('.')
        .and_then(|(family, position)| {
            let size = size(position)?;
            Some(match family {
                "tablet" => Resolution::Tablet(size),
                "phone" => Resolution::Phone(size),
                "widescreen" => Resolution::Widescreen(size),
                _ => return None,
            })
        })
        .ok_or_else(|| unrecognized(values, MODE, mode))
}

fn preset(family: &str, size: Size) -> String {
    let position = match size {
        Size::VeryLarge => 0,
        Size::Large => 1,
        Size::Medium => 2,
        Size::Small => 3,
    };
    format!("{family}.{position}")
}

fn whole(value: u16) -> String {
    format!("{value}.000000")
}

fn text<'a>(values: &'a Object, key: &str) -> Result<&'a str, Fault> {
    values.get(key).and_then(Value::as_str).ok_or_else(|| {
        reply::malformed(
            &format!("a reply without the text value {key}"),
            &Value::Object(values.clone()),
        )
    })
}

fn unrecognized(values: &Object, key: &str, value: &str) -> Fault {
    reply::unrecognized(key, &Value::String(value.to_owned()), values)
}
