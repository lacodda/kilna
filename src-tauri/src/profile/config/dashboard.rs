//! The first screen: which panels stand in its two columns, and how.

use serde::{Deserialize, Serialize};

use crate::error::Reason;

use super::overview::{WIDGET_SIZES, one_of};
use super::unique;

/// The ways a panel may draw its works: small cards, a table, chips, large
/// cards with the cover.
pub const PANEL_VIEWS: [&str; 4] = ["tile", "table", "chips", "cover"];

/// The dashboard as the owner of a space laid it out.
///
/// Each column is a list in its reading order. A column that is absent is the
/// one the window ships and keeps following it as it changes; an empty one was
/// emptied by hand and stays empty.
///
/// The words are checked on save and not by the parser, for the reason
/// [`super::OverviewConfig`] gives.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct DashboardConfig {
    /// The wide column: the week, and the works in hand kind by kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub lead: Option<Vec<PanelPlacement>>,
    /// The narrow column beside it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub side: Option<Vec<PanelPlacement>>,
}

/// One panel in its column.
///
/// The id is the window's - `week`, `kind:song`, `running` - and one this
/// build does not know is kept and not drawn, as a widget of the overview is.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
pub struct PanelPlacement {
    pub id: String,
    /// One of [`PANEL_VIEWS`]; absent is the first of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub view: Option<String>,
    /// One of [`WIDGET_SIZES`], for the wide column: `m` is half of it, and
    /// anything else, or nothing, is the whole width.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub size: Option<String>,
}

impl DashboardConfig {
    /// What is wrong with the dashboard as written, in the words of
    /// [`super::ProfileConfig::problems`].
    pub(super) fn validate_into(&self, problems: &mut Vec<Reason>) {
        for column in [&self.lead, &self.side].into_iter().flatten() {
            unique(
                problems,
                Reason::of("place.dashboardPanels"),
                column.iter().map(|panel| panel.id.clone()),
            );
            for (index, panel) in column.iter().enumerate() {
                let place = Reason::of("place.dashboardPanel")
                    .param("n", index + 1)
                    .param("key", panel.id.as_str());
                if let Some(view) = &panel.view
                    && !PANEL_VIEWS.contains(&view.as_str())
                {
                    let (head, last) = one_of(&PANEL_VIEWS);
                    problems.push(
                        Reason::of("problem.panelView")
                            .param("place", place.clone())
                            .param("head", head)
                            .param("last", last)
                            .param("view", view.as_str()),
                    );
                }
                if let Some(size) = &panel.size
                    && !WIDGET_SIZES.contains(&size.as_str())
                {
                    let (head, last) = one_of(&WIDGET_SIZES);
                    problems.push(
                        Reason::of("problem.widgetSize")
                            .param("place", place)
                            .param("head", head)
                            .param("last", last)
                            .param("size", size.as_str()),
                    );
                }
            }
        }
    }
}
