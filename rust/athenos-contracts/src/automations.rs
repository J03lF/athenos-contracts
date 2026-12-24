//! What a project does by itself (CMP-5): three switches, all off until
//! somebody turns them on. The gateway parses request bodies with these
//! types before forwarding; the TypeScript in `src/generated/automations/`
//! is generated from them (see `tests/ts_bindings.rs`). Request bodies
//! refuse unknown fields.
//!
//! - `GET /work/projects/:id/automations`: [`ProjectAutomationsResponse`],
//!   for whoever reads the project.
//! - `PUT /work/projects/:id/automations`: changes what the body names
//!   ([`UpdateProjectAutomationsRequest`]), for `project.edit`; answers the
//!   whole.
//!
//! Every response is wrapped as `{ "data": … }`.
//!
//! - `close_parent`: when the last open subtask is finished, the parent
//!   goes to the first `done` status of its own project.
//! - `start_parent`: when a subtask leaves `open`, a parent that is still
//!   `open` goes to the first `in_progress` status of its own project.
//! - `remind_waiting`: a ticket that is longer in one status than so many
//!   days puts one notice ([`crate::notices::NOTICE_TICKET_WAITING`]) in
//!   the inbox of one person: whom it is assigned to, else who created it
//!   (for a customer's request the responsible person of the form), else
//!   the project's lead; always somebody who reads the project that day.
//!   One notice a stay in the status; none when there is nobody.
//!
//! The parent's project decides, and the settings count for what happens
//! after they were turned on. A move is made with the rights of whoever
//! turned the switch on, through the same rules as theirs (`ticket.close`,
//! required fields, WIP limits), and never gives an approval; what holds
//! the ticket back leaves it where it is. The feed line names nobody and
//! says [`VIA_AUTOMATION`]: `{ "automation": "parent_closed" }`. When the
//! subtask that caused it goes back, so does the parent, unless somebody
//! moved it since.

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use utoipa::ToSchema;

use crate::Patch;

/// The key in `metadata.via` of a status change an automation made; the
/// value is one of [`ParentMove`].
pub const VIA_AUTOMATION: &str = "automation";

/// The days of [`WaitingReminder::after_days`].
pub const WAITING_DAYS_MIN: i32 = 1;
pub const WAITING_DAYS_MAX: i32 = 90;

/// `400` reason of a [`WaitingReminder::status`] a ticket does not wait in:
/// a finished one, or one the workspace does not have.
pub const WAITING_STATUS_REASON: &str = "waiting_status";

/// What an automation did to a parent, as its feed line says it
/// ([`VIA_AUTOMATION`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "automations/")]
pub enum ParentMove {
    /// The last open subtask was finished.
    ParentClosed,
    /// A subtask was started.
    ParentStarted,
    /// That subtask went back, and the parent with it.
    Undone,
}

impl ParentMove {
    pub const ALL: [Self; 3] = [Self::ParentClosed, Self::ParentStarted, Self::Undone];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ParentClosed => "parent_closed",
            Self::ParentStarted => "parent_started",
            Self::Undone => "undone",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|made| made.as_str() == raw)
    }
}

/// One of the two switches that move a parent.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "automations/")]
pub struct AutomationSwitch {
    pub on: bool,
    /// Whoever turned it on: the moves are made with their rights. `null`
    /// while it is off, and for a guest.
    pub set_by: Option<String>,
    /// Their display name, resolved by the server; `null` like `set_by`,
    /// and when the account is gone.
    pub set_by_name: Option<String>,
    /// It is on and does nothing: whoever turned it on is gone or no longer
    /// edits tickets here. Turned off and on again, it is the caller's.
    pub resting: bool,
}

/// Which status is watched, and for how long a ticket may wait there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "automations/")]
pub struct WaitingReminder {
    /// The key of a status of the workspace that is not finished.
    pub status: String,
    /// [`WAITING_DAYS_MIN`] to [`WAITING_DAYS_MAX`] days of 24 hours.
    pub after_days: i32,
}

/// `GET /work/projects/:id/automations`, and what a `PUT` answers.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "automations/")]
pub struct ProjectAutomationsResponse {
    pub close_parent: AutomationSwitch,
    pub start_parent: AutomationSwitch,
    /// `null`: nobody is reminded. Also once the status it names is gone.
    pub remind_waiting: Option<WaitingReminder>,
    /// Whether the reader may change them.
    pub can_edit: bool,
    /// Rises with every change; 0 while nobody made one.
    pub version: i64,
}

/// `PUT /work/projects/:id/automations`: changes what it names, the rest
/// stays.
///
/// A switch that is on already stays whose it is. Another version than
/// `expected_version` is a `409` `ATH-RES-003` with the settings as they are
/// now (`details.current`), and nothing is written.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "automations/")]
pub struct UpdateProjectAutomationsRequest {
    /// `version` as the client last read it.
    pub expected_version: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub close_parent: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub start_parent: Option<bool>,
    /// `null` turns the reminder off. The days count from when it was
    /// turned on or its status changed, at the earliest.
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    #[schema(value_type = Option<WaitingReminder>)]
    pub remind_waiting: Patch<WaitingReminder>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_move_reads_as_it_is_written() {
        for made in ParentMove::ALL {
            assert_eq!(ParentMove::parse(made.as_str()), Some(made));
            assert_eq!(serde_json::to_value(made).ok(), Some(json!(made.as_str())));
        }
        assert_eq!(ParentMove::parse("closed"), None);
    }

    /// A project nobody has set up: everything off, and version 0 to
    /// change it from.
    #[test]
    fn everything_is_off_at_first() {
        let off = json!({ "on": false, "set_by": null, "set_by_name": null, "resting": false });
        assert_eq!(
            serde_json::to_value(ProjectAutomationsResponse::default()).ok(),
            Some(json!({
                "close_parent": off, "start_parent": off, "remind_waiting": null,
                "can_edit": false, "version": 0,
            }))
        );
    }

    #[test]
    fn a_change_names_only_what_it_changes() {
        let read = |body: serde_json::Value| {
            serde_json::from_value::<UpdateProjectAutomationsRequest>(body).expect("a change")
        };
        let on = json!({ "expected_version": 0, "close_parent": true });
        assert_eq!(read(on.clone()).remind_waiting, Patch::Absent);
        assert_eq!(serde_json::to_value(read(on.clone())).ok(), Some(on));
        let off = json!({ "expected_version": 3, "remind_waiting": null });
        assert_eq!(read(off.clone()).remind_waiting, Patch::Null);
        assert_eq!(serde_json::to_value(read(off.clone())).ok(), Some(off));
        let set = json!({
            "expected_version": 3, "remind_waiting": { "status": "blocked", "after_days": 5 },
        });
        assert_eq!(serde_json::to_value(read(set.clone())).ok(), Some(set));
    }

    #[test]
    fn requests_refuse_what_they_do_not_know() {
        for body in [
            json!({ "close_parent": true }),
            json!({ "expected_version": 1, "set_by": "u1" }),
            json!({ "expected_version": 1, "remind_waiting": { "status": "blocked" } }),
            json!({ "expected_version": 1,
                    "remind_waiting": { "status": "blocked", "after_days": 5, "to": "u1" } }),
        ] {
            assert!(
                serde_json::from_value::<UpdateProjectAutomationsRequest>(body.clone()).is_err(),
                "{body}"
            );
        }
    }
}
