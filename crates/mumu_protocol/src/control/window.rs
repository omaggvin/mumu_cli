use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};

use super::{acknowledged, Action};
use crate::{
    reply::{self, Object},
    text::{optional, words},
    Fault, HostPath, Package, Target,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ShowWindow;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HideWindow;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct LayoutWindow {
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct WindowRect {
    pub x: i32,
    pub y: i32,
    pub width: NonZeroU32,
    pub height: NonZeroU32,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct CreateShortcut {
    pub name: Option<String>,
    pub icon: Option<HostPath>,
    pub package: Option<Package>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DeleteShortcut;

#[derive(Deserialize)]
struct Wire {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

acknowledged!(ShowWindow, |_show| words(["show_window"]));
acknowledged!(HideWindow, |_hide| words(["hide_window"]));
acknowledged!(DeleteShortcut, |_delete| words(["shortcut", "delete"]));
acknowledged!(CreateShortcut, |shortcut| {
    let mut args = words(["shortcut", "create"]);
    optional(&mut args, "--name", shortcut.name.as_ref());
    optional(
        &mut args,
        "--icon",
        shortcut.icon.as_ref().map(|icon| &icon.0),
    );
    optional(
        &mut args,
        "--package",
        shortcut.package.as_ref().map(|package| &package.0),
    );
    args
});

impl<T: Target> Action<T> for LayoutWindow {
    type Outcome = Option<WindowRect>;

    fn words(&self) -> Vec<String> {
        let mut args = words(["layout_window"]);
        optional(&mut args, "--pos_x", self.x);
        optional(&mut args, "--pos_y", self.y);
        optional(&mut args, "--size_w", self.width);
        optional(&mut args, "--size_h", self.height);
        args
    }

    fn outcome(&self, reply: Object) -> Result<Option<WindowRect>, Fault> {
        let wire: Wire = reply::parsed(reply)?;
        Ok(
            match (NonZeroU32::new(wire.width), NonZeroU32::new(wire.height)) {
                (Some(width), Some(height)) => Some(WindowRect {
                    x: wire.x,
                    y: wire.y,
                    width,
                    height,
                }),
                _ => None,
            },
        )
    }
}
