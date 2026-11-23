//! The boot answer (P9a of the speed plan 2026-11-18):
//! `POST /auth/refresh?boot=1`.
//!
//! A start of the web needs four answers before its first page can decide
//! anything: the person's workspaces, their consent status, their settings
//! and the flag set. Asked after the refresh, they are a second round trip
//! behind it. With `?boot=1` the edge reads them itself, in parallel and
//! with the refreshed user, and answers them beside the session
//! ([`AuthBootResponse`]):
//!
//! ```json
//! { "data": { "token": "…", "expires_at": "…", "user": { "id": "…" } },
//!   "boot": { "workspaces": [], "legal_consent": { "required": false },
//!             "settings": null, "flags": [] } }
//! ```
//!
//! - `data` is the refresh's answer as without the parameter
//!   ([`AuthSession`], the refresh token taken out by the edge as always).
//!   The rotation, the refresh cookie and every refused status (401, 403,
//!   429, 503) are the plain refresh's: exactly one rotation per call, and
//!   only a 2xx carries `boot`.
//! - Each part of [`BootFacts`] is the `data` of the read it replaces, the
//!   same type the web's own read gets, and stands alone: a part whose read
//!   failed, was refused or missed its deadline is `null`, and the web reads
//!   that one itself, as it does without `boot`. `null` never means "empty"
//!   or "not needed".
//! - The session never waits for a part: each has its own short deadline
//!   (300–500 ms) and no retry, and a late part goes out as `null`. A part
//!   that fails never fails the refresh and never signs anyone out.
//! - Mixed versions: an edge before P9a drops the unknown query parameter
//!   (its refresh row forwards none) and answers the plain refresh without
//!   `boot`; the web then reads all four itself. A web before P9a never
//!   sends the parameter and never sees `boot`.

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use utoipa::ToSchema;

use crate::auth::{AuthSession, FeatureFlagState};
use crate::legal::LegalConsentStatus;
use crate::user::UserSettingsResponse;
use crate::workspace::WorkspaceResponse;

/// The query parameter of the boot variant (`?boot=1`).
pub const BOOT_PARAM: &str = "boot";

/// Its one value. Any other value, or none, is the plain refresh.
pub const BOOT_PARAM_VALUE: &str = "1";

/// Whether a query string (without the `?`) asks for the boot answer:
/// `boot=1` among its parameters. `boot`, `boot=0` or `boot=true` do not.
pub fn wants_boot(query: &str) -> bool {
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .any(|(key, value)| key == BOOT_PARAM && value == BOOT_PARAM_VALUE)
}

/// What the web needs before its first page, read by the edge with the
/// refreshed user. Each part is `null` when its read failed, was refused or
/// came too late; the web then reads that part itself.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "boot/")]
pub struct BootFacts {
    /// `GET /workspaces`: the person's workspaces (the `data` of
    /// [`crate::workspace::WorkspaceListResponse`]); `[]` for someone in
    /// none.
    pub workspaces: Option<Vec<WorkspaceResponse>>,
    /// `GET /user/legal-consent`: while `required` is `true` the shell stays
    /// locked. `null` is never read as "no consent needed": the web asks
    /// itself.
    pub legal_consent: Option<LegalConsentStatus>,
    /// `GET /user/settings`: the person's settings row.
    pub settings: Option<UserSettingsResponse>,
    /// `GET /auth/features`: every flag as a signed-in client sees it (the
    /// `data` of [`crate::auth::FeatureFlagListResponse`]).
    pub flags: Option<Vec<FeatureFlagState>>,
}

impl BootFacts {
    /// No part is `null`: the web needs none of the four reads.
    pub fn is_complete(&self) -> bool {
        self.workspaces.is_some()
            && self.legal_consent.is_some()
            && self.settings.is_some()
            && self.flags.is_some()
    }
}

/// `POST /auth/refresh?boot=1`: the refresh's envelope with [`BootFacts`]
/// beside `data`, as a list's `meta` sits beside its `data`. `boot` is
/// absent from a plain refresh, from an edge before P9a and from every
/// refused refresh.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct AuthBootResponse {
    pub data: AuthSession,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boot: Option<BootFacts>,
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use serde_json::json;

    fn session() -> serde_json::Value {
        json!({
            "token": "t",
            "expires_at": "2026-11-23T12:00:00Z",
            "user": {
                "id": "u", "email": "a@b.ch", "display_name": "A",
                "role": "user", "status": "active"
            }
        })
    }

    #[test]
    fn only_boot_one_asks_for_the_boot_answer() {
        assert!(wants_boot("boot=1"));
        assert!(wants_boot("x=2&boot=1"));
        assert!(!wants_boot(""));
        assert!(!wants_boot("boot"));
        assert!(!wants_boot("boot=0"));
        assert!(!wants_boot("boot=true"));
        assert!(!wants_boot("reboot=1"));
    }

    /// The plain refresh's answer reads as a boot answer without `boot`,
    /// and a boot answer without `boot` writes no `boot` key: the web
    /// before P9a and an edge before P9a both see today's shape.
    #[test]
    fn the_boot_answer_is_the_refresh_plus_an_optional_boot() {
        let plain = json!({ "data": session() });
        let read: AuthBootResponse = serde_json::from_value(plain.clone()).unwrap();
        assert_eq!(read.boot, None);
        assert_eq!(serde_json::to_value(&read).unwrap(), plain);
    }

    /// A late or failed part is `null`, the others stand; a part missing
    /// from the JSON reads as `null` too.
    #[test]
    fn every_part_stands_alone() {
        let wire = json!({
            "data": session(),
            "boot": {
                "workspaces": [],
                "legal_consent": {
                    "current_version": "2026-10-28", "accepted_version": null,
                    "accepted_at": null, "required": true
                },
                "settings": null,
                "flags": [{ "key": "module.ticket_check", "enabled": true }]
            }
        });
        let read: AuthBootResponse = serde_json::from_value(wire.clone()).unwrap();
        let boot = read.boot.clone().unwrap();
        assert_eq!(boot.workspaces, Some(vec![]));
        assert!(boot.legal_consent.as_ref().unwrap().required);
        assert_eq!(boot.settings, None);
        assert!(!boot.is_complete());
        // `null` goes out as `null`, not left out.
        assert_eq!(serde_json::to_value(&read).unwrap(), wire);
        let sparse: BootFacts = serde_json::from_value(json!({ "flags": [] })).unwrap();
        assert_eq!(sparse.workspaces, None);
        assert_eq!(sparse.legal_consent, None);
        assert_eq!(sparse.flags, Some(vec![]));
        assert!(!BootFacts::default().is_complete());
    }
}
