//! State categories (`Proposed`/`InProgress`/`Resolved`/`Completed`/`Removed`) and colors per work
//! item type. `wit/workitemtypes/{type}/states` is the authority: it lists every state of the
//! type. `backlogconfiguration.workItemTypeMappedStates` is only the fallback for a type whose
//! states couldn't be read, since it leaves some out (`Removed`, and states the team's backlog
//! doesn't map). This is how the app reasons about custom states without hardcoding their names.

use std::collections::HashMap;

use ado_client::{BacklogConfigurationDto, WorkItemStateDto};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StateCategory {
    Proposed,
    InProgress,
    Resolved,
    Completed,
    Removed,
    Unknown,
}

impl StateCategory {
    pub fn parse(s: &str) -> Self {
        match s {
            "Proposed" => Self::Proposed,
            "InProgress" => Self::InProgress,
            "Resolved" => Self::Resolved,
            "Completed" => Self::Completed,
            "Removed" => Self::Removed,
            _ => Self::Unknown,
        }
    }

    /// Work is finished (counts towards progress, no overdue warning).
    pub fn is_done(self) -> bool {
        matches!(self, Self::Resolved | Self::Completed)
    }

    /// ADO's default color for the category (hex without `#`), used when a state has none.
    pub fn default_color(self) -> &'static str {
        match self {
            Self::Proposed => "b2b2b2",
            Self::InProgress => "007acc",
            Self::Resolved => "ff9d00",
            Self::Completed => "339933",
            Self::Removed | Self::Unknown => "6b7686",
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Proposed => "Proposed",
            Self::InProgress => "InProgress",
            Self::Resolved => "Resolved",
            Self::Completed => "Completed",
            Self::Removed => "Removed",
            Self::Unknown => "Unknown",
        }
    }
}

/// Work item type → ordered states with their categories.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StateMap {
    types: HashMap<String, Vec<(String, StateCategory)>>,
    /// Work item type → state → color (hex without `#`), as ADO shows it.
    #[serde(default)]
    colors: HashMap<String, HashMap<String, String>>,
}

/// Pickers list states by category, `Proposed` first.
fn category_order(c: StateCategory) -> u8 {
    match c {
        StateCategory::Proposed => 0,
        StateCategory::InProgress => 1,
        StateCategory::Resolved => 2,
        StateCategory::Completed => 3,
        StateCategory::Removed => 4,
        StateCategory::Unknown => 5,
    }
}

impl StateMap {
    /// The fallback map; [`StateMap::set_type_states`] replaces each type it has read.
    pub fn from_backlog(cfg: &BacklogConfigurationDto) -> Self {
        let types = cfg
            .work_item_type_mapped_states
            .iter()
            .map(|t| {
                let mut states: Vec<(String, StateCategory)> = t
                    .states
                    .iter()
                    .map(|(s, c)| (s.clone(), StateCategory::parse(c)))
                    .collect();
                // HashMap order is random: sort by category, then name, for stable pickers.
                states.sort_by(|a, b| {
                    category_order(a.1)
                        .cmp(&category_order(b.1))
                        .then_with(|| a.0.cmp(&b.0))
                });
                (t.work_item_type_name.clone(), states)
            })
            .collect();
        Self {
            types,
            colors: HashMap::new(),
        }
    }

    /// Records every state of one type, with its category and color, from
    /// `wit/workitemtypes/{type}/states`. Keeps ADO's order within each category.
    pub fn set_type_states(&mut self, work_item_type: &str, states: &[WorkItemStateDto]) {
        let mut list: Vec<(String, StateCategory)> = states
            .iter()
            .map(|s| (s.name.clone(), StateCategory::parse(&s.category)))
            .collect();
        if !list.is_empty() {
            list.sort_by_key(|(_, c)| category_order(*c));
            self.types.insert(work_item_type.to_owned(), list);
        }
        let colors = states
            .iter()
            .filter_map(|s| Some((s.name.clone(), s.color.clone()?.to_ascii_lowercase())))
            .collect();
        self.colors.insert(work_item_type.to_owned(), colors);
    }

    /// The state's ADO color (hex without `#`), else its category's default.
    pub fn color(&self, work_item_type: &str, state: &str) -> String {
        self.colors
            .get(work_item_type)
            .and_then(|c| c.get(state))
            .cloned()
            .unwrap_or_else(|| {
                self.category(work_item_type, state)
                    .default_color()
                    .to_owned()
            })
    }

    pub fn category(&self, work_item_type: &str, state: &str) -> StateCategory {
        self.types
            .get(work_item_type)
            .and_then(|s| s.iter().find(|(name, _)| name == state))
            .map(|(_, c)| *c)
            .unwrap_or(StateCategory::Unknown)
    }

    /// States of a type, Proposed first.
    pub fn states(&self, work_item_type: &str) -> Vec<String> {
        self.types
            .get(work_item_type)
            .map(|s| s.iter().map(|(n, _)| n.clone()).collect())
            .unwrap_or_default()
    }

    /// Every state name in `category` across `types` (for WIQL filters).
    pub fn states_in(&self, types: &[String], category: StateCategory) -> Vec<String> {
        let mut out: Vec<String> = types
            .iter()
            .filter_map(|t| self.types.get(t))
            .flatten()
            .filter(|(_, c)| *c == category)
            .map(|(n, _)| n.clone())
            .collect();
        out.sort();
        out.dedup();
        out
    }
}
