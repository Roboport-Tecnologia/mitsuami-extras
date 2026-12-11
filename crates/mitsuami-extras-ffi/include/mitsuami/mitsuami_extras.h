/* mitsuami-extras' C ABI. Generated from mitsuami-extras-ffi's source by its tests/header.rs: don't edit. */

#ifndef MITSUAMI_EXTRAS_H
#define MITSUAMI_EXTRAS_H

#include "mitsuami.h"

#ifdef __cplusplus
extern "C" {
#endif // __cplusplus

/**
 * A text area with a placeholder on every platform
 * (`TextAreaWithPlaceholder`): a column holding the platform's text area,
 * which grows to fill it. Returns the column, which is sized and placed
 * as any node; `*area` gets the text area, for its other props (its
 * accessible name, lines, read-only) and its events (`Changed` as the
 * user types). Set its value with `mitsuami_extras_text_area_set_value`,
 * not on the text area, so the hint follows it. 0 on failure.
 *
 * # Safety
 * `placeholder` is a string as mitsuami's functions take them; `area` is
 * null or points to a `u32`.
 */
MITSUAMI_API uint32_t mitsuami_extras_create_text_area(MitsuamiStr placeholder, uint32_t *area);

/**
 * Sets the text area's text, which the user then edits: the hint shows
 * while it's empty. `id` is the column the create function returned.
 *
 * # Safety
 * `value` is a string as mitsuami's functions take them.
 */
MITSUAMI_API bool mitsuami_extras_text_area_set_value(uint32_t id, MitsuamiStr value);

/**
 * Sets the placeholder. `id` is the column the create function returned.
 *
 * # Safety
 * `placeholder` is a string as mitsuami's functions take them.
 */
MITSUAMI_API bool mitsuami_extras_text_area_set_placeholder(uint32_t id, MitsuamiStr placeholder);

/**
 * A field with its error message under it (`FieldWithError`): a column
 * holding `content` (the field, or a row with it and its buttons) and the
 * message, shown while there's an error. `field` is the text field the
 * error marks (`Prop::Error`): `content` itself, or a node in it. Returns
 * the column, which is sized and placed as any node. Set the error with
 * `mitsuami_extras_field_set_error`. 0 on failure.
 */
MITSUAMI_API uint32_t mitsuami_extras_create_field_with_error(uint32_t content, uint32_t field);

/**
 * Sets what's wrong with the field; empty: nothing. `id` is the column
 * the create function returned.
 *
 * # Safety
 * `error` is a string as mitsuami's functions take them.
 */
MITSUAMI_API bool mitsuami_extras_field_set_error(uint32_t id, MitsuamiStr error);

#ifdef __cplusplus
}  // extern "C"
#endif  // __cplusplus

#endif  /* MITSUAMI_EXTRAS_H */
