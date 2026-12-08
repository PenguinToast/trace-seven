// Only the identity of the open choice survives a save. Established
// amounts and selections belong to its typed data or the enclosing rule.
export type Choice = Readonly<{
  choose: string
  card?: string
  mechanic?: string
  contest?: 'psi' | 'trace'
  route?: string
  ordinal?: number
  cardType?: string
}>

// Printed amounts, prices, descriptions and UI indices do not identify
// a decision. A variant distinguishes genuinely different selections.
export function decisionKind(rule: Choice) {
  const { choose, card, mechanic, route, contest, ordinal, cardType } = rule
  return { choose, ...(card && { card }), ...(mechanic && { mechanic }), ...(route && { route }),
    ...(contest && { contest }), ...(ordinal && { ordinal }), ...(cardType && { cardType }) }
}

// Compact, unambiguous reference into the position data dictionary. Prices,
// wording and optional hints are deliberately absent from the key.
export function selectionKey({ card, mechanic, choose, contest, route, ordinal, cardType }: Choice) {
  if (card && mechanic || typeof choose !== 'string' || !choose ||
      [choose, card, mechanic, contest, route, cardType].some(v => v !== undefined &&
        (typeof v !== 'string' || !v || v.includes('/') || v.startsWith('@'))) ||
      ordinal !== undefined && (!Number.isSafeInteger(ordinal) || ordinal < 1))
    throw Error('Invalid decision identity')
  const source = card ?? (mechanic ? '@' + mechanic : '')
  return [source, choose, contest, route, ordinal, cardType].map(v => v ?? '').join('/').replace(/\/+$/, '')
}
