/**
 * Text templates (CMP-12): the snippets and the ticket templates of a
 * workspace. Generated from `rust/athenos-contracts/src/text_templates.rs`
 * by ts-rs; the limits and reasons below mirror the constants there.
 *
 * Every response is wrapped as `{ data: … }`. Ids are UUID strings,
 * timestamps RFC 3339.
 *
 * Using a template copies it: a ticket or a comment never points at the one
 * it came from. `fields` may name a type or a label deleted since; whoever
 * uses the template leaves it out. A guest reads an empty list. A refused
 * write answers `409` with `details.reason` below, or `409` `ATH-RES-003`
 * with the template as it is now (`details.current`) when it changed
 * meanwhile.
 */

/** Templates of one kind in one workspace. */
export const TEXT_TEMPLATES_PER_KIND = 100;
/** A template's name, after trimming. */
export const TEXT_TEMPLATE_MAX_NAME_CHARS = 60;
/** A snippet, in characters: what a comment takes. */
export const SNIPPET_MAX_CHARS = 4000;
/** A ticket template's description, in UTF-8 bytes. */
export const TICKET_TEMPLATE_BODY_MAX_BYTES = 8 * 1024;
/** Labels of one ticket template. */
export const TICKET_TEMPLATE_MAX_LABELS = 50;
/** `409` reason of a create past the limit (`details.limit`). */
export const TEXT_TEMPLATE_LIMIT_REASON = 'text_template_limit';
/** `409` reason of a name another template of the kind has. */
export const TEXT_TEMPLATE_NAME_TAKEN_REASON = 'text_template_name_taken';

export type { CreateTextTemplateRequest } from '../generated/text_templates/CreateTextTemplateRequest';
export type { TextTemplateFields } from '../generated/text_templates/TextTemplateFields';
export type { TextTemplateKind } from '../generated/text_templates/TextTemplateKind';
export type { TextTemplateListResponse } from '../generated/text_templates/TextTemplateListResponse';
export type { TextTemplateResponse } from '../generated/text_templates/TextTemplateResponse';
export type { UpdateTextTemplateRequest } from '../generated/text_templates/UpdateTextTemplateRequest';
