use std::{cell::RefCell, collections::BTreeSet};

use serde::{Deserialize, Serialize};

use super::{
    wire::{self, Text},
    Memory, Screen,
};
use crate::{reply::Object, Fault, HostPath, UnixMicros};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SettingFacts {
    pub product_version: String,
    pub core_version: String,
    pub screen: Screen,
    pub cpu_cores: u8,
    pub memory: Memory,
    pub remote_target: String,
    pub bridge_available: bool,
    pub sort_type: u32,
    pub device_created: Option<UnixMicros>,
    pub device_thumbnail: Option<HostPath>,
    pub limits: Limits,
    pub offered: Offered,
    pub presets: Presets,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Bounds<N> {
    pub min: N,
    pub max: N,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Limits {
    pub width: Bounds<u16>,
    pub height: Bounds<u16>,
    pub dpi: Bounds<u16>,
    pub brightness: Bounds<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Offered {
    pub cpu_cores: Vec<u8>,
    pub best_cpu_cores: u8,
    pub memory: Vec<Memory>,
    pub best_memory: Memory,
    pub low_frame_rate_limits: Vec<u8>,
    pub bridge_cards: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Presets {
    pub cpu_cores: Tiers<u8>,
    pub memory: Tiers<Memory>,
    pub gpu_model: Tiers<String>,
    pub tablet: Sizes<Screen>,
    pub phone: Sizes<Screen>,
    pub widescreen: Sizes<Screen>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Tiers<T> {
    pub low: T,
    pub middle: T,
    pub high: T,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Sizes<T> {
    pub very_large: T,
    pub large: T,
    pub medium: T,
    pub small: T,
}

pub(crate) struct Reader<'a> {
    values: &'a Object,
    read: RefCell<BTreeSet<String>>,
}

impl<'a> Reader<'a> {
    pub(crate) fn new(values: &'a Object) -> Self {
        Self {
            values,
            read: RefCell::new(BTreeSet::new()),
        }
    }

    #[cfg(test)]
    pub(crate) fn consulted(self) -> BTreeSet<String> {
        self.read.into_inner()
    }

    fn has(&self, key: &str) -> bool {
        self.values.contains_key(key)
    }

    fn text(&self, key: &str) -> Result<&'a str, Fault> {
        self.read.borrow_mut().insert(key.to_owned());
        wire::value(self.values, key)
    }

    fn with<T>(&self, key: &str, parse: impl FnOnce(&str) -> Option<T>) -> Result<T, Fault> {
        parse(self.text(key)?).ok_or_else(|| wire::unrecognized(self.values, key))
    }

    fn number<N: std::str::FromStr>(&self, key: &str) -> Result<N, Fault> {
        self.with(key, wire::whole_number)
    }

    fn bounds<N: std::str::FromStr>(&self, key: &str) -> Result<Bounds<N>, Fault> {
        Ok(Bounds {
            min: self.number(&format!("{key}.min"))?,
            max: self.number(&format!("{key}.max"))?,
        })
    }

    fn tiers<T>(&self, key: &str, parse: fn(&str) -> Option<T>) -> Result<Tiers<T>, Fault> {
        Ok(Tiers {
            low: self.with(&format!("{key}.low"), parse)?,
            middle: self.with(&format!("{key}.middle"), parse)?,
            high: self.with(&format!("{key}.high"), parse)?,
        })
    }

    fn screen(&self, suffix: &str) -> Result<Screen, Fault> {
        Ok(Screen {
            width: self.number(&format!("resolution_width{suffix}"))?,
            height: self.number(&format!("resolution_height{suffix}"))?,
            dpi: self.number(&format!("resolution_dpi{suffix}"))?,
        })
    }

    fn sizes(&self, shape: &str) -> Result<Sizes<Screen>, Fault> {
        Ok(Sizes {
            very_large: self.screen(&format!(".{shape}.0"))?,
            large: self.screen(&format!(".{shape}.1"))?,
            medium: self.screen(&format!(".{shape}.2"))?,
            small: self.screen(&format!(".{shape}.3"))?,
        })
    }

    fn offer<T>(
        &self,
        key: &str,
        parse: fn(&str) -> Option<T>,
    ) -> Result<(Vec<T>, Option<T>), Fault> {
        self.with(key, |text| {
            let (items, best) = text.strip_prefix('[')?.split_once(']')?;
            let items = items
                .split(',')
                .filter(|item| !item.is_empty())
                .map(parse)
                .collect::<Option<Vec<T>>>()?;
            let best = match best {
                "" => None,
                best => Some(parse(best.strip_prefix("(best=")?.strip_suffix(')')?)?),
            };
            Some((items, best))
        })
    }

    fn best<T>(&self, key: &str, parse: fn(&str) -> Option<T>) -> Result<(Vec<T>, T), Fault> {
        let (items, best) = self.offer(key, parse)?;
        match best {
            Some(best) => Ok((items, best)),
            None => Err(wire::unrecognized(self.values, key)),
        }
    }

    pub(crate) fn facts(&self) -> Result<SettingFacts, Fault> {
        let (cpu_cores, best_cpu_cores) = self.best("performance_cpu.list", wire::whole_number)?;
        let (memory, best_memory) = self.best("performance_mem.list", Memory::read)?;
        let (low_frame_rate_limits, _) =
            self.offer("dynamic_low_frame_rate_limit.list", wire::whole_number)?;
        let (bridge_cards, _) = self.offer("net_bridge_card.list", |card| Some(card.to_owned()))?;
        let device_created = match self.has("device_create_timestamp") {
            true => Some(UnixMicros(self.number("device_create_timestamp")?)),
            false => None,
        };
        let device_thumbnail = match self.has("device_thumbnail") {
            true => Some(HostPath(self.text("device_thumbnail")?.to_owned())),
            false => None,
        };
        Ok(SettingFacts {
            product_version: self.text("product_version")?.to_owned(),
            core_version: self.text("core_version")?.to_owned(),
            screen: self.screen("")?,
            cpu_cores: self.number("vm_cpu")?,
            memory: self.with("vm_mem", Memory::read)?,
            remote_target: self.text("remote_target_uuid")?.to_owned(),
            bridge_available: self.with("net_bridge.enabled", bool::read)?,
            sort_type: self.number("device_sort_type")?,
            device_created,
            device_thumbnail,
            limits: Limits {
                width: self.bounds("resolution_width")?,
                height: self.bounds("resolution_height")?,
                dpi: self.bounds("resolution_dpi")?,
                brightness: self.bounds("screen_brightness")?,
            },
            offered: Offered {
                cpu_cores,
                best_cpu_cores,
                memory,
                best_memory,
                low_frame_rate_limits,
                bridge_cards,
            },
            presets: Presets {
                cpu_cores: self.tiers("performance_cpu", wire::whole_number)?,
                memory: self.tiers("performance_mem", Memory::read)?,
                gpu_model: self.tiers("gpu_model", |model| Some(model.to_owned()))?,
                tablet: self.sizes("tablet")?,
                phone: self.sizes("phone")?,
                widescreen: self.sizes("widescreen")?,
            },
        })
    }
}
