use super::idx::SlotIndex;

#[derive(Debug, Clone)]
pub enum VmIndex {
    All,
    One(SlotIndex),
    Many(Vec<SlotIndex>),
}

impl VmIndex {
    pub(crate) fn to_arg(&self) -> String {
        match self {
            VmIndex::All => "all".to_string(),
            VmIndex::One(i) => i.to_string(),
            VmIndex::Many(v) => v
                .iter()
                .map(|i| i.to_string())
                .collect::<Vec<_>>()
                .join(","),
        }
    }
}

impl From<SlotIndex> for VmIndex {
    fn from(i: SlotIndex) -> Self {
        VmIndex::One(i)
    }
}

impl From<Vec<SlotIndex>> for VmIndex {
    fn from(v: Vec<SlotIndex>) -> Self {
        VmIndex::Many(v)
    }
}
