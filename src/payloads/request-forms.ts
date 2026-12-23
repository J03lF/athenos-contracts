/**
 * Customer requests (CMP-7): a project's public form, the status link of a
 * request and a ticket's customer. Generated from
 * `rust/athenos-contracts/src/request_forms.rs` by ts-rs; the routes and
 * refusals are described there.
 *
 * Every response is wrapped as `{ data: … }`. The status key is the
 * customer's whole credential: it travels in a body only, never in a path
 * or a query.
 */
export type { CommentVisibility } from '../generated/request_forms/CommentVisibility';
export type { CustomerRequestComment } from '../generated/request_forms/CustomerRequestComment';
export type { CustomerRequestState } from '../generated/request_forms/CustomerRequestState';
export type { CustomerRequestStatus } from '../generated/request_forms/CustomerRequestStatus';
export type { CustomerRequestStatusRequest } from '../generated/request_forms/CustomerRequestStatusRequest';
export type { PublicRequestForm } from '../generated/request_forms/PublicRequestForm';
export type { ReplyToCustomerRequest } from '../generated/request_forms/ReplyToCustomerRequest';
export type { RequestFormResponse } from '../generated/request_forms/RequestFormResponse';
export type { RequestLanguage } from '../generated/request_forms/RequestLanguage';
export type { RequestLimits } from '../generated/request_forms/RequestLimits';
export type { SetRequestFormRequest } from '../generated/request_forms/SetRequestFormRequest';
export type { SubmitCustomerRequest } from '../generated/request_forms/SubmitCustomerRequest';
export type { SubmittedCustomerRequest } from '../generated/request_forms/SubmittedCustomerRequest';
export type { TicketCustomer } from '../generated/request_forms/TicketCustomer';
export type { TicketCustomerLinkResponse } from '../generated/request_forms/TicketCustomerLinkResponse';
export type { TicketCustomerResponse } from '../generated/request_forms/TicketCustomerResponse';
export * from '../generated/request_forms/request-form-constants';
