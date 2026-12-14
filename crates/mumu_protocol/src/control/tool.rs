use serde::{Deserialize, Serialize};

use super::acknowledged;
use crate::text::{flag, words};

pub use crate::range::CpuCap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolFunction {
    Rotate,
    GoHome,
    GoBack,
    TopMost,
    Fullscreen,
    Shake,
    Screenshot,
    VolumeUp,
    VolumeDown,
    VolumeMute,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TriggerToolFunction(pub ToolFunction);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Point {
    pub x: u32,
    pub y: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolCommand {
    Tap(Point),
    Swipe {
        from: Point,
        to: Point,
        milliseconds: u32,
    },
    Text(String),
    Line(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RunToolCommand(pub ToolCommand);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SetCpuCap(pub CpuCap);

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Degrees", into = "Degrees")]
pub struct Coordinates {
    longitude: f64,
    latitude: f64,
}

#[derive(Serialize, Deserialize)]
struct Degrees {
    longitude: f64,
    latitude: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Locate(pub Coordinates);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gyro {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl ToolFunction {
    pub const ALL: [Self; 10] = [
        Self::Rotate,
        Self::GoHome,
        Self::GoBack,
        Self::TopMost,
        Self::Fullscreen,
        Self::Shake,
        Self::Screenshot,
        Self::VolumeUp,
        Self::VolumeDown,
        Self::VolumeMute,
    ];

    pub fn wire(self) -> &'static str {
        match self {
            Self::Rotate => "rotate",
            Self::GoHome => "go_home",
            Self::GoBack => "go_back",
            Self::TopMost => "top_most",
            Self::Fullscreen => "fullscreen",
            Self::Shake => "shake",
            Self::Screenshot => "screenshot",
            Self::VolumeUp => "volume_up",
            Self::VolumeDown => "volume_down",
            Self::VolumeMute => "volume_mute",
        }
    }
}

impl Coordinates {
    pub fn new(longitude: f64, latitude: f64) -> Option<Self> {
        ((-180.0..=180.0).contains(&longitude) && (-90.0..=90.0).contains(&latitude)).then_some(
            Self {
                longitude,
                latitude,
            },
        )
    }

    pub fn longitude(&self) -> f64 {
        self.longitude
    }

    pub fn latitude(&self) -> f64 {
        self.latitude
    }
}

impl TryFrom<Degrees> for Coordinates {
    type Error = crate::OutOfRange;

    fn try_from(degrees: Degrees) -> Result<Self, crate::OutOfRange> {
        Self::new(degrees.longitude, degrees.latitude).ok_or(crate::OutOfRange)
    }
}

impl From<Coordinates> for Degrees {
    fn from(coordinates: Coordinates) -> Self {
        Self {
            longitude: coordinates.longitude,
            latitude: coordinates.latitude,
        }
    }
}

fn tool<const N: usize>(verb: &str, flags: [(&str, String); N]) -> Vec<String> {
    let mut args = words(["tool"]);
    args.push(verb.to_owned());
    for (name, value) in flags {
        flag(&mut args, name, value);
    }
    args
}

acknowledged!(TriggerToolFunction, |trigger| tool(
    "func",
    [("--name", trigger.0.wire().to_owned())]
));
acknowledged!(RunToolCommand, |run| match &run.0 {
    ToolCommand::Tap(point) => tool(
        "cmd",
        [("--cmd", format!("input tap {} {}", point.x, point.y))]
    ),
    ToolCommand::Swipe {
        from,
        to,
        milliseconds,
    } => tool(
        "cmd",
        [(
            "--cmd",
            format!(
                "input swipe {} {} {} {} {milliseconds}",
                from.x, from.y, to.x, to.y
            )
        )]
    ),
    ToolCommand::Text(text) => tool(
        "cmd",
        [("--cmd", "input_text".to_owned()), ("--text", text.clone())]
    ),
    ToolCommand::Line(line) => tool("cmd", [("--cmd", line.clone())]),
});
acknowledged!(SetCpuCap, |cap| tool(
    "downcpu",
    [("--cap", cap.0.percent().to_string())]
));
acknowledged!(Locate, |locate| tool(
    "location",
    [
        ("--longitude", locate.0.longitude().to_string()),
        ("--latitude", locate.0.latitude().to_string())
    ]
));
acknowledged!(Gyro, |gyro| tool(
    "gyro",
    [
        ("--gyro_x", gyro.x.to_string()),
        ("--gyro_y", gyro.y.to_string()),
        ("--gyro_z", gyro.z.to_string())
    ]
));
