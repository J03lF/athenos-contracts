//! A project's service targets (CMP-11): how long the first response and
//! the resolution of a ticket may take, per priority. The gateway parses
//! request bodies with these types before forwarding; the TypeScript in
//! `src/generated/sla_targets/` is generated from them (see
//! `tests/ts_bindings.rs`). Request bodies refuse unknown fields.
//!
//! Every response is wrapped as `{ "data": … }`. Ids and timestamps travel
//! as strings (UUID, RFC 3339).
//!
//! Off until somebody switches it on. Then every ticket raised from that
//! moment on (`applies_from`) counts against the target of its priority;
//! older ones stay as they are, so switching it on never floods a project
//! with missed targets. The hours run around the clock, at weekends too.
//! The core puts the targets on the tickets within a minute, after a
//! change of the priority or the project too.
//!
//! The first response is a comment of somebody else than the reporter (on
//! a customer's request: one the customer reads), or the ticket's move into
//! work by somebody, or by a merged pull request; a start by the project's
//! automation (`crate::automations`) is none, nobody took the ticket up. A
//! ticket resolved before one was answered by that, and a comment on it
//! later changes nothing.
//!
//! Permissions (`crate::policy`): whoever reads the project reads the
//! targets; `workspace.settings.edit` of its workspace writes. A write on
//! another version than the current one answers `409` `ATH-RES-003` with
//! the targets as they are now (`details.current`), an archived project
//! `409`, a target out of bounds `400` (`details.field`).

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use utoipa::ToSchema;

use crate::work::TicketPriority;

/// The shortest target, in minutes.
pub const SLA_TARGET_MIN_MINUTES: u32 = 5;
/// The longest target, in minutes: 365 days.
pub const SLA_TARGET_MAX_MINUTES: u32 = 365 * 24 * 60;

/// How long a ticket of one priority may take, in minutes from the moment
/// it was raised.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "sla_targets/")]
pub struct SlaTarget {
    #[schema(value_type = String)]
    pub priority: TicketPriority,
    /// Until the first response.
    pub response_minutes: u32,
    /// Until it is resolved; never less than `response_minutes`.
    pub resolution_minutes: u32,
}

/// A target as it is kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "sla_targets/")]
pub struct ProjectSlaTarget {
    /// What a ticket that counts against it names in `sla_policy_id`. It
    /// stays through every change of the minutes.
    pub policy_id: String,
    #[schema(value_type = String)]
    pub priority: TicketPriority,
    pub response_minutes: u32,
    pub resolution_minutes: u32,
}

/// `GET` and `PUT /work/projects/:id/sla-targets`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "sla_targets/")]
pub struct ProjectSlaTargetsResponse {
    pub project_id: String,
    pub enabled: bool,
    /// RFC 3339: when they were switched on; only tickets raised since
    /// count. `null` while they are off.
    pub applies_from: Option<String>,
    /// One per priority, the most urgent first. While they are off: the
    /// last ones, or none when there never were any.
    pub targets: Vec<ProjectSlaTarget>,
    /// For `PUT` (`expected_version`); 0 before the first save.
    pub version: i64,
}

/// `PUT /work/projects/:id/sla-targets`: all of them at once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "sla_targets/")]
pub struct SetProjectSlaTargetsRequest {
    /// `version` of the targets as the client last read them.
    pub expected_version: i64,
    pub enabled: bool,
    /// One per priority, all four. Empty only to switch off what was never
    /// set: the last targets stay either way.
    pub targets: Vec<SlaTarget>,
}

/// The priorities a project has targets for, the most urgent first.
pub const SLA_TARGET_PRIORITIES: [TicketPriority; 4] = [
    TicketPriority::Critical,
    TicketPriority::High,
    TicketPriority::Medium,
    TicketPriority::Low,
];

/// Why targets are refused, and at which place of the request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlaTargetsProblem {
    /// Not exactly one per priority.
    Priorities,
    /// A response time out of bounds, at this place of `targets`.
    Response(usize),
    /// A resolution time out of bounds or shorter than the response time.
    Resolution(usize),
}

impl SlaTargetsProblem {
    /// The part of the request, for `details.field`.
    pub fn field(self) -> String {
        match self {
            Self::Priorities => "targets".to_owned(),
            Self::Response(at) => format!("targets.{at}.response_minutes"),
            Self::Resolution(at) => format!("targets.{at}.resolution_minutes"),
        }
    }

    /// Said in the `400`.
    pub const fn message(self) -> &'static str {
        match self {
            Self::Priorities => "name one target for each of the four priorities",
            Self::Response(_) => "the first response takes 5 minutes to 365 days",
            Self::Resolution(_) => {
                "the resolution takes 5 minutes to 365 days and no less than the first response"
            }
        }
    }
}

impl SetProjectSlaTargetsRequest {
    /// The targets when they can be kept: one per priority within the
    /// bounds. None at all is fine for switching off.
    pub fn check(&self) -> Result<(), SlaTargetsProblem> {
        if self.targets.is_empty() && !self.enabled {
            return Ok(());
        }
        let one_each = self.targets.len() == SLA_TARGET_PRIORITIES.len()
            && SLA_TARGET_PRIORITIES
                .iter()
                .all(|p| self.targets.iter().any(|t| t.priority == *p));
        if !one_each {
            return Err(SlaTargetsProblem::Priorities);
        }
        let within = SLA_TARGET_MIN_MINUTES..=SLA_TARGET_MAX_MINUTES;
        for (at, target) in self.targets.iter().enumerate() {
            if !within.contains(&target.response_minutes) {
                return Err(SlaTargetsProblem::Response(at));
            }
            if !within.contains(&target.resolution_minutes)
                || target.resolution_minutes < target.response_minutes
            {
                return Err(SlaTargetsProblem::Resolution(at));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    fn request(enabled: bool, minutes: [(u32, u32); 4]) -> SetProjectSlaTargetsRequest {
        SetProjectSlaTargetsRequest {
            expected_version: 0,
            enabled,
            targets: SLA_TARGET_PRIORITIES
                .into_iter()
                .zip(minutes)
                .map(
                    |(priority, (response_minutes, resolution_minutes))| SlaTarget {
                        priority,
                        response_minutes,
                        resolution_minutes,
                    },
                )
                .collect(),
        }
    }

    const FINE: [(u32, u32); 4] = [(60, 1440), (240, 2880), (1440, 7200), (2880, 14_400)];

    #[test]
    fn one_target_per_priority_or_nothing_to_switch_off() {
        assert_eq!(request(true, FINE).check(), Ok(()));
        assert_eq!(request(false, FINE).check(), Ok(()));
        let none = SetProjectSlaTargetsRequest {
            targets: Vec::new(),
            ..request(false, FINE)
        };
        assert_eq!(none.check(), Ok(()));
        let on = SetProjectSlaTargetsRequest {
            enabled: true,
            ..none
        };
        assert_eq!(on.check(), Err(SlaTargetsProblem::Priorities));

        let mut three = request(true, FINE);
        three.targets.pop();
        assert_eq!(three.check(), Err(SlaTargetsProblem::Priorities));
        // Off with only some of them would lose the others.
        three.enabled = false;
        assert_eq!(three.check(), Err(SlaTargetsProblem::Priorities));

        let mut twice = request(true, FINE);
        twice.targets[3].priority = TicketPriority::Critical;
        assert_eq!(twice.check(), Err(SlaTargetsProblem::Priorities));
    }

    #[test]
    fn the_minutes_stay_within_the_bounds() {
        let with = |at: usize, pair: (u32, u32)| {
            let mut minutes = FINE;
            minutes[at] = pair;
            request(true, minutes).check()
        };
        assert_eq!(with(0, (5, 5)), Ok(()));
        assert_eq!(with(3, (5, SLA_TARGET_MAX_MINUTES)), Ok(()));
        assert_eq!(with(1, (4, 60)), Err(SlaTargetsProblem::Response(1)));
        assert_eq!(
            with(2, (60, SLA_TARGET_MAX_MINUTES + 1)),
            Err(SlaTargetsProblem::Resolution(2))
        );
        assert_eq!(
            with(2, (120, 60)),
            Err(SlaTargetsProblem::Resolution(2)),
            "resolved before it was answered"
        );
        assert_eq!(
            SlaTargetsProblem::Resolution(2).field(),
            "targets.2.resolution_minutes"
        );
    }

    #[test]
    fn the_wire_names_priorities_and_refuses_unknown_fields() {
        let body = r#"{"expected_version":3,"enabled":true,"targets":[
            {"priority":"critical","response_minutes":60,"resolution_minutes":1440}]}"#;
        let read: SetProjectSlaTargetsRequest = serde_json::from_str(body).unwrap();
        assert_eq!(read.targets[0].priority, TicketPriority::Critical);
        assert!(serde_json::from_str::<SetProjectSlaTargetsRequest>(
            r#"{"expected_version":3,"enabled":true,"targets":[],"office_hours":true}"#
        )
        .is_err());
    }
}
