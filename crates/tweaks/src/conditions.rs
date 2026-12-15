//! A tweak's `when`: the machine facts it needs before this PC lists or applies it.

use serde::Deserialize;

use crate::adapter::Vendor;
use crate::machine::Machine;

/// Every field that is set must hold; an empty `when` holds everywhere.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct When {
    /// An adapter from this vendor is installed.
    pub gpu: Option<Vendor>,
    pub min_build: Option<u32>,
    pub max_build: Option<u32>,
    /// At least one of these services is installed (names ignore case).
    pub any_service: Option<Vec<String>>,
}

impl When {
    pub fn holds(&self, m: &Machine) -> bool {
        self.gpu.is_none_or(|v| m.adapters.iter().any(|a| a.vendor == Some(v)))
            && self.min_build.is_none_or(|b| m.build >= b)
            && self.max_build.is_none_or(|b| m.build <= b)
            && self.any_service.as_ref().is_none_or(|l| l.iter().any(|s| m.services.iter().any(|i| i.eq_ignore_ascii_case(s))))
    }
}
