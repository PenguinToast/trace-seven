// Common matchups for teaching. The engine checks each card's actual
// abilities, including AI breakers and ice with more than one subtype.
export const breakerPairs = [
  { type: 'fracter', ice: 'barrier', plural: 'barriers', iceCard: 'palisade', breaker: 'cleaver' },
  { type: 'decoder', ice: 'code gate', plural: 'code gates', iceCard: 'whitespace', breaker: 'unity' },
  { type: 'killer', ice: 'sentry', plural: 'sentries', iceCard: 'tithe', breaker: 'carmen' },
] as const
