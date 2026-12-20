// Both render as plain strings. Only the card resolver produces a LocalizedTitle.
declare const cardValue: unique symbol
declare const printedValue: unique symbol
declare const displayValue: unique symbol
export type LocalizedTitle = string & { readonly [cardValue]: true }
// Unqualified spellings belong in search, imports and on the printed art.
export type PrintedTitle = string & { readonly [printedValue]: true }
export type DisplayText = string & { readonly [displayValue]: true }

// Already formatted UI text (e.g. a date). Player data goes through opaque().
export function display(value: string): DisplayText { return value as DisplayText }
