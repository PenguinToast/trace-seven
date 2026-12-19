// SQL predicates for a matches row aliased as m. Only parameter placeholders
// are interpolated. Expiry depends on the reader's clock, even before cleanup.
type Clock = `$${number}`

export const guestActive = (now: Clock) => `coalesce((m.summary).guest_expires > ${now}, true)`
export const openActive = (now: Clock) => `coalesce((m.summary).open_expires > ${now}, true)`

// Expired recordings can still appear in account histories. A finished game
// has no open deadline, even if the original document still contains one.
export const visibleMatch = (now: Clock) => `${guestActive(now)} AND ${openActive(now)}`
export const retainedRecording = (now: Clock) =>
  `(NOT (m.summary).finished OR (NOT (m.summary).pruned AND coalesce((m.summary).replay_expires > ${now}, true)))`
