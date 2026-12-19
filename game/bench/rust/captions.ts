/** Portable subset of the v2 English captions. Use only the acting seat's
 * public option fields. Never parse a key, raw label, translated message or
 * hidden card reference. Keep the templates paired with src/captions.rs. */
import { cards } from '../../catalog.ts'
import type { Action, View } from '../../types.ts'
import vocabulary from './compact_titles.json' with { type: 'json' }
import type { compact } from './tensor.ts'

type Row = ReturnType<typeof compact>

// Compact checkpoints retain the historical spelling for every print.
// A new print needs an explicit entry even if the display title is unchanged.
const titles: Readonly<Record<string, string>> = Object.freeze(vocabulary)
const ids = Object.keys(cards)
if (ids.length !== Object.keys(titles).length || ids.some(id => !Object.hasOwn(titles, id) || !titles[id]))
  throw Error('Compact print vocabulary changed')

// These are frozen compact checkpoint codes, paired with Server in Rust.
// A change to engine or client server names must not change a tensor.
function serverLabel(id: string) {
  if (id === 'hq') return 'HQ'
  if (id === 'rd') return 'R&D'
  if (id === 'archives') return 'Archives'
  if (id === 'new') return 'New remote'
  if (/^remote[1-9]\d*$/.test(id)) return 'Server ' + id.slice(6)
  throw Error('Unknown compact server')
}

function hash(text: string) {
  let n = 0
  for (let i = 0; i < text.length; i++) n = Math.imul(n, 31) + text.charCodeAt(i)
  return n
}

// v2 hashes the untranslated prompt template, including its placeholders.
// No prompt ('') and an unimplemented prompt (undefined) are distinct.
function prompt(v: View) {
  if (v.phase === 'mulligan') return 'Keep these five cards or redraw once?'
  if (v.phase === 'access') return 'Access · {0}'
  if (v.phase !== 'choice') return ''
  // A shortcut such as "skip the rest" need not have a pick purpose.
  // Only a purpose shared by the typed options can describe the menu.
  let purpose: Action['pickPurpose']
  for (const a of v.actions) {
    if (a.pickPurpose === undefined) continue
    if (purpose !== undefined && purpose !== a.pickPurpose) return
    purpose = a.pickPurpose
  }
  switch (purpose) {
    case 'access': return '@join'
    case 'order': return 'Resolve which ability first?'
    case 'discard': return 'Discard down to {0} cards'
    case 'replace': {
      const optional = v.actions.some(a => a.mode === 'decline')
      if (v.side === 'corp') return optional ? 'Trash an existing card before installing?' : 'Trash ice to afford this install'
      return optional ? 'Trash a program before installing?' : 'Free memory · Trash a program'
    }
  }
}

function pass(v: View, row: Row) {
  if (v.phase === 'movement' && !v.window && v.run)
    return v.run.position > 1 ? 'Approach next ice' : 'Approach ' + serverLabel(v.run.server)
  if (v.phase === 'approach-ice' || v.phase === 'encounter-ice') {
    const ice = row.board.find(b => b[1] === 15 && b[16])
    if (ice && v.phase === 'approach-ice' && v.side === 'corp' && !ice[5]) return 'Leave unrezzed'
    if (ice && v.phase === 'encounter-ice' && v.side === 'runner')
      return ice[13] ? 'Resolve remaining subroutines' : 'Continue past ice'
  }
  return 'Pass priority'
}

const price = (fee: number) => ' · ' + (fee < 0 ? 'X' : fee) + '₡'

// Fixed base wording deliberately omits contextual warning text, optional
// host discounts, extra steal costs and other per-card decorations.
function label(v: View, row: Row, a: Action, fee: number) {
  const c = a.id ? cards[a.id] : undefined
  switch (a.kind) {
    case 'keep': return 'Keep hand'
    case 'mulligan': return 'Redraw hand'
    case 'credit': return 'Gain 1 credit'
    case 'draw': return 'Draw 1 card'
    case 'end-turn': return 'End turn'
    case 'jack-out': return 'Jack out'
    case 'continue': return pass(v, row)
    case 'purge': return 'Purge virus counters · 3 clicks'
    case 'remove-tag': return 'Remove a tag' + price(fee)
    case 'trash-resource': return c && 'Trash ' + titles[c.id] + price(fee)
    case 'advance': return c && 'Advance ' + titles[c.id] + price(fee)
    case 'score': return c && 'Score ' + titles[c.id]
    case 'rez': return c && 'Rez ' + titles[c.id] + price(fee)
    case 'play': {
      if (!c) return
      const play = c.type === 'operation' || c.type === 'event'
      return (play ? 'Play ' : 'Install ') + titles[c.id] +
        (a.server ? ' → ' + serverLabel(a.server) : '') + price(fee)
    }
    case 'run':
      if (a.server) return 'Run ' + serverLabel(a.server) + (fee ? price(fee) : '') +
        (a.clickCost ? ' · ' + a.clickCost + ' clicks' : '')
      return
    case 'select': return c && titles[c.id]
    case 'choice': {
      if (a.mode === 'decline' && a.pickPurpose === 'replace') return 'Decline'
      if (typeof a.mode === 'string' && (a.pickPurpose === 'run' || a.pickPurpose === 'moveUpgrade'))
        return serverLabel(a.mode)
      if (a.access === 'leave') return 'Leave card'
      if (a.access === 'steal' && v.accessing?.id)
        return 'Steal ' + titles[v.accessing.id] + (fee ? price(fee) : '')
      if (a.access === 'trash' && !a.accessSource && a.creditCost != null) return 'Trash' + price(fee)
      if (a.access) return
      if (a.answer !== undefined) return a.answer ? 'Yes' : 'No'
      if (a.server) return serverLabel(a.server)
      if (a.pickPurpose === 'psiBid' && typeof a.mode === 'number') return a.mode + '₡'
      return c && titles[c.id]
    }
  }
}

/** Apply after live ice enrichment, before caching the seat's selected row. */
export function captions(v: View, row: Row): void {
  if (row.actions.length !== v.actions.length) throw Error('Caption menu length mismatch')
  const key = prompt(v), code = hash(key ?? '')
  row.state[44] = key === undefined ? 0 : (code & 31) - 16
  row.state[45] = key === undefined ? 0 : ((code >>> 5) & 31) - 16
  row.actions.forEach((option, i) => {
    const a = v.actions[i]
    // Server choices retain their own destination slot, and replacements
    // carry a separate decline bit. Other string modes keep the existing
    // discriminator to avoid merging distinct choices with the same title.
    const server = (a.pickPurpose === 'run' || a.pickPurpose === 'moveUpgrade') &&
      typeof a.mode === 'string' && option[4] !== 0
    const decline = a.pickPurpose === 'replace' && a.mode === 'decline'
    if (!server && !decline && (typeof a.mode === 'string' ? a.mode : a.abilityMode ?? a.trigger)) return
    const text = label(v, row, a, option[5])
    const code = hash(text ?? '')
    option[22] = text === undefined ? 0 : (code & 63) - 32
    option[23] = text === undefined ? 0 : ((code >>> 6) & 63) - 32
  })
}
