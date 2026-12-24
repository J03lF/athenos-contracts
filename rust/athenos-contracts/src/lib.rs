//! Athenos Contracts
//!
//! Shared DTOs that backend services and clients agree on.

pub mod access_keys;
pub mod account;
pub mod activity;
pub mod admin;
pub mod athenos_ai;
pub mod attachments;
pub mod auth;
pub mod boot;
pub mod calendar;
pub mod calendar_feeds;
pub mod code_links;
pub mod common;
pub mod dashboard;
pub mod data_transfer;
pub mod docs;
pub mod edit;
pub mod favorites;
pub mod field_assignments;
pub mod field_definitions;
pub mod guest_access;
pub mod integrations;
pub mod legal;
pub mod limits;
pub mod listing;
pub mod mail;
pub mod notices;
pub mod notifications;
pub mod overrides;
pub mod patch;
pub mod persistence;
pub mod policy;
pub mod project_stats;
pub mod queues;
pub mod release_notes;
pub mod request_forms;
pub mod roadmap;
pub mod roles;
pub mod search;
pub mod shared_views;
pub mod status_rules;
pub mod teams;
pub mod text_templates;
pub mod ticket_changes;
pub mod ticket_check;
pub mod ticket_types;
pub mod timer;
pub mod user;
pub mod work;
pub mod workflow;
pub mod workspace;

pub use common::{ApiError, ApiErrorCode, ApiErrorEnvelope, ApiResponse, ListMeta, ListResponse};
pub use patch::Patch;
pub use persistence::DbEnum;
