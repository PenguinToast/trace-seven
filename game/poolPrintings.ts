import catalog from './data/poolPrintings.json' with { type: 'json' }

export type CardPrinting = Readonly<{ code: string; set: string; artist: string; imageCode: string }>
export const cardPrintings: Readonly<Partial<Record<string, readonly CardPrinting[]>>> =
  Object.assign(Object.create(null), catalog satisfies Record<string, CardPrinting[]>)

// Printing preferences are copied at the deal. Only catalog printing codes can
// be chosen. An omitted card follows the pool, even after a format change.
export type Printings = Record<string, string>
export type PrintingEdits = Record<string, string | null>
export function isPrinting(card: string, code: unknown): code is string {
  return cardPrintings[card]?.some(p => p.code === code) ?? false
}

export function validPrintings(choices: unknown): choices is Printings {
  return !!choices && typeof choices === 'object' && !Array.isArray(choices) &&
    Object.entries(choices).every(([card, code]) => isPrinting(card, code))
}

export function editPrintings(current: Printings | undefined, edits: PrintingEdits): Printings {
  const next = { ...current }
  for (const [card, code] of Object.entries(edits)) {
    if (code === null) delete next[card]
    else if (isPrinting(card, code)) next[card] = code
  }
  return next
}

// A missing map from an older tab means no edits. An empty map can
// explicitly reset choices that existed when this device last synced.
export function mergePrintings(base?: Printings, local = base, remote = base) {
  if (!local) return remote
  const edits: PrintingEdits = {}
  for (const card of Object.keys({ ...base, ...local })) {
    if (base?.[card] !== local[card]) edits[card] = local[card] ?? null
  }
  return editPrintings(remote, edits)
}
