/**
 * The person's own account (W9): the deletion check, the deletion and the
 * data export (`/user/account/*`); the password change (W13); feedback for
 * the people who run the installation (`/user/feedback`, G-153).
 *
 * Generated from `rust/athenos-contracts/src/account.rs` by ts-rs.
 */
export type { WorkspaceRef } from '../generated/account/WorkspaceRef';
export type { AccountDeletionCheck } from '../generated/account/AccountDeletionCheck';
export type { DeleteAccountRequest } from '../generated/account/DeleteAccountRequest';
export type { DeleteAccountResponse } from '../generated/account/DeleteAccountResponse';
export type { ChangePasswordRequest } from '../generated/account/ChangePasswordRequest';
export type { ChangePasswordResponse } from '../generated/account/ChangePasswordResponse';
export type { SendFeedbackRequest } from '../generated/account/SendFeedbackRequest';
export type { SendFeedbackResponse } from '../generated/account/SendFeedbackResponse';
export {
  FEEDBACK_LIMIT_CODE,
  FEEDBACK_MESSAGE_MAX_CHARS,
  FEEDBACK_MESSAGE_MIN_CHARS,
  FEEDBACK_PER_PERSON_PER_DAY,
  FEEDBACK_UNAVAILABLE_CODE,
} from '../generated/account/feedback-constants';
export type { ExportedConsent } from '../generated/account/ExportedConsent';
export type { ExportedWorkspace } from '../generated/account/ExportedWorkspace';
export type { ExportedTicket } from '../generated/account/ExportedTicket';
export type { ExportedComment } from '../generated/account/ExportedComment';
export type { ExportedWorkLog } from '../generated/account/ExportedWorkLog';
export type { ExportedProfilePicture } from '../generated/account/ExportedProfilePicture';
export type { AccountExport } from '../generated/account/AccountExport';
