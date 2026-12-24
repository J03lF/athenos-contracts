//! Repeating tickets (CMP-9). The gateway parses request bodies with these
//! types before forwarding; the TypeScript in
//! `src/generated/ticket_recurrences/` is generated from them (see
//! `tests/ts_bindings.rs`). Request bodies refuse unknown fields.
//!
//! - `GET    /work/tickets/:id/recurrence`: how the ticket repeats
//!   ([`TicketRecurrenceStateResponse`]).
//! - `PUT    /work/tickets/:id/recurrence`: sets it or replaces it
//!   ([`SetTicketRecurrenceRequest`], answers [`TicketRecurrenceResponse`]).
//! - `DELETE /work/tickets/:id/recurrence`: it repeats no more (`204`, also
//!   when it never did).
//!
//! Every response is wrapped as `{ "data": … }`. Days are calendar days
//! (`YYYY-MM-DD`) in the recurrence's own zone.
//!
//! A ticket with a recurrence is the **original**. On each day of the rule
//! the core creates a **new** ticket from it, as the original is on that
//! day: title, description, type, priority, points, team, assignee, labels
//! and custom fields. Comments, files, pictures, logged time, the due date,
//! the sprint, the release and the subtasks stay with the original. The new
//! ticket does not repeat itself; the original goes on unchanged.
//!
//! The rule is the calendar's ([`RecurrenceRule`]). It says on which days a
//! *new* ticket comes, always after the day it was set: the original is
//! that day's own. A `count` counts the new tickets. Days missed while the
//! server or the ticket rested are not all made up for: the last of them
//! gets a ticket, the others none.
//!
//! A new ticket is created by whoever set the recurrence last (`set_by`),
//! with the rights they have on that day and within their quotas: what a
//! full quota holds back comes later. When the person is gone, may not do
//! it any more, the project is archived, or the original could not be
//! created as it is, the recurrence pauses ([`TicketRecurrencePause`]);
//! setting it again goes on from the next day of the rule. While the
//! original is in the trash it rests. An archived choice and an archived
//! type do not come along: the field's default takes the choice's place,
//! the workspace's default type the type's.
//!
//! The new ticket's `ticket_created` activity and audit line name the
//! original (`repeated_from`, its id).
//!
//! One person has at most [`TICKET_RECURRENCES_PER_PERSON`] running
//! recurrences; paused ones and those that have run out do not count.
//!
//! Permissions (`crate::policy`): whoever reads the ticket reads this; a
//! guest, of the workspace or of single projects, is told of none.
//! `ticket.edit` on the ticket and `ticket.create` in its project write. A
//! customer request cannot repeat ([`TICKET_RECURRENCE_CUSTOMER_REASON`]):
//! its words are the customer's.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use utoipa::ToSchema;

use crate::calendar::RecurrenceRule;

/// `409` reason of a recurrence for a ticket a customer wrote.
pub const TICKET_RECURRENCE_CUSTOMER_REASON: &str = "ticket_recurrence_customer_request";
/// `400` reason of a rule with no day left after today.
pub const TICKET_RECURRENCE_NO_DAY_REASON: &str = "ticket_recurrence_no_day";
/// Running recurrences one person may have set, over every workspace.
pub const TICKET_RECURRENCES_PER_PERSON: usize = 100;
/// `409` reason of one past [`TICKET_RECURRENCES_PER_PERSON`]
/// (`details.limit`).
pub const TICKET_RECURRENCE_LIMIT_REASON: &str = "ticket_recurrence_limit";

/// Why no new ticket comes until somebody sets the recurrence again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "ticket_recurrences/")]
pub enum TicketRecurrencePause {
    /// The account of whoever set it is gone or closed.
    PersonGone,
    /// They no longer read the ticket or no longer create tickets there.
    RightLost,
    /// The project is archived.
    ProjectArchived,
    /// The original lacks what a new ticket must have there: a required
    /// field or the estimate.
    Incomplete,
    /// A value of the original is not allowed any more, such as an archived
    /// choice in a required field.
    ValueRefused,
}

impl TicketRecurrencePause {
    pub const ALL: [Self; 5] = [
        Self::PersonGone,
        Self::RightLost,
        Self::ProjectArchived,
        Self::Incomplete,
        Self::ValueRefused,
    ];

    /// The text the database stores
    /// (`athenos_ticket_recurrences.paused_reason`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PersonGone => "person_gone",
            Self::RightLost => "right_lost",
            Self::ProjectArchived => "project_archived",
            Self::Incomplete => "incomplete",
            Self::ValueRefused => "value_refused",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|pause| pause.as_str() == raw)
    }
}

/// How a ticket repeats.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "ticket_recurrences/")]
pub struct TicketRecurrenceResponse {
    pub ticket_id: String,
    pub rule: RecurrenceRule,
    /// The first day of the rule, from which intervals and a `count` run.
    pub start_day: String,
    /// The IANA zone the days are in.
    pub time_zone: String,
    /// The day of the next new ticket; `None` when the rule has run out and
    /// while it is paused.
    pub next_day: Option<String>,
    /// The day of the rule the latest new ticket was made for.
    pub last_day: Option<String>,
    pub paused: Option<TicketRecurrencePause>,
    /// Whoever set it last: new tickets are theirs, with their rights.
    pub set_by: String,
    /// Rises with every change by a person: a change names the one it was
    /// made from. It begins anywhere, so one that is removed and set anew
    /// has none of the versions from before.
    pub version: i64,
}

/// `GET /work/tickets/:id/recurrence`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "ticket_recurrences/")]
pub struct TicketRecurrenceStateResponse {
    /// `None`: the ticket does not repeat, or the reader is a guest.
    pub recurrence: Option<TicketRecurrenceResponse>,
    /// Whether the reader may set, change and remove it.
    pub can_edit: bool,
}

/// `PUT /work/tickets/:id/recurrence`: the whole recurrence, in place of
/// the one there was. A paused one goes on, and the caller answers for the
/// new tickets from now on (`set_by`).
///
/// Another version than `expected_version` is a `409` `ATH-RES-003` with
/// the recurrence as it is now (`details.current`), and nothing is written;
/// so is no version while there is a recurrence. A version while there is
/// none any more is a `404`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "ticket_recurrences/", optional_fields)]
pub struct SetTicketRecurrenceRequest {
    /// `version` of the recurrence as the client last read it; absent for a
    /// ticket that did not repeat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_version: Option<i64>,
    pub rule: RecurrenceRule,
    /// Where the rule begins, in 2000 to 2100. The first new ticket comes
    /// on the rule's first day from here on that is after today; for the
    /// `start_day` the recurrence has, with the rule it has, intervals and
    /// a `count` go on as they were.
    #[schema(value_type = String)]
    pub start_day: NaiveDate,
    /// The IANA zone of the days. Without it: the caller's zone setting,
    /// else [`crate::calendar::SERIES_DEFAULT_TIME_ZONE`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_zone: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::{RecurrenceEnd, RecurrenceFrequency, Weekday};
    use serde_json::json;

    fn every_monday() -> RecurrenceRule {
        RecurrenceRule {
            frequency: RecurrenceFrequency::Weekly,
            interval: 1,
            weekdays: vec![Weekday::Mo],
            monthly: None,
            end: RecurrenceEnd::Never,
        }
    }

    #[test]
    fn a_pause_reads_as_it_is_written() {
        for pause in TicketRecurrencePause::ALL {
            assert_eq!(TicketRecurrencePause::parse(pause.as_str()), Some(pause));
            assert_eq!(
                serde_json::to_value(pause).ok(),
                Some(json!(pause.as_str()))
            );
        }
        assert_eq!(TicketRecurrencePause::parse("paused"), None);
    }

    #[test]
    fn a_ticket_that_does_not_repeat_says_so() {
        assert_eq!(
            serde_json::to_value(TicketRecurrenceStateResponse::default()).ok(),
            Some(json!({ "recurrence": null, "can_edit": false }))
        );
    }

    #[test]
    fn a_request_names_the_rule_and_where_it_begins() {
        let body = json!({
            "rule": {
                "frequency": "weekly", "interval": 1, "weekdays": ["mo"],
                "end": { "kind": "never" },
            },
            "start_day": "2026-12-28",
        });
        let parsed: SetTicketRecurrenceRequest =
            serde_json::from_value(body.clone()).expect("a recurrence");
        assert_eq!(parsed.rule, every_monday());
        assert_eq!(parsed.expected_version, None);
        assert_eq!(serde_json::to_value(&parsed).ok(), Some(body));
    }

    #[test]
    fn requests_refuse_what_they_do_not_know() {
        let rule = serde_json::to_value(every_monday()).expect("a rule");
        for body in [
            json!({ "rule": rule, "start_day": "2026-12-28", "ticket_id": "x" }),
            json!({ "rule": rule, "start_day": "28.12.2026" }),
            json!({ "rule": rule }),
            json!({ "start_day": "2026-12-28" }),
            json!({ "rule": { "frequency": "hourly", "interval": 1, "end": { "kind": "never" } },
                    "start_day": "2026-12-28" }),
        ] {
            assert!(
                serde_json::from_value::<SetTicketRecurrenceRequest>(body.clone()).is_err(),
                "{body}"
            );
        }
    }
}
