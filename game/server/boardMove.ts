import { nativeBoardMove } from '../engine/native.ts'
import { movePrefix, type BoardPlan } from '../protocol.ts'
import type { Side } from '../types.ts'
import { check, identifier, isRecord, plain, type Fields } from './validation.ts'

// Numeric keys belong to historical positions. Match authenticates the
// versioned key and optional public name against the live decision.
export const decisionKey = /^\d+\.(?:\d+|[\w-]{43}(?:\/[\w-]+)?)$/

// Only selection fields cross the native boundary. Never forward credentials,
// client metadata or the remainder of a puzzle author request.
const fields = Object.keys({
  trashInstalled: true, reverseGroups: true, archives: true, reviewPrograms: true, fundingPlan: true,
  keepTurnPass: true, passOnApproach: true, runServer: true, iceHost: true, rigHost: true,
  pickKeys: true, orderKeys: true, discards: true, breakPlan: true, gripBreak: true,
} satisfies Record<keyof BoardPlan, true>)

// Matches board_move::Invalid. These are the same errors as the reference
// path, including the priority when several fields conflict.
const errors = [
  '', 'Invalid request', 'Invalid selection of installed cards', 'That action is unavailable',
  'Invalid card selection', 'Invalid install plan', 'Invalid turn pass', 'Invalid approach and pass',
  'Invalid run target', 'Invalid install host', 'Invalid discard selection', 'Invalid selection of subroutines',
]
const unrepresentable = -0x8000_0000 // i32::MIN from board_move::parse

function parseNative(side: Side, wire: string, p: Fields) {
  if (!nativeBoardMove) return
  const selection: Fields = {}
  let present = false
  for (const field of fields) {
    if (p[field] === undefined) continue
    selection[field] = p[field]
    present = true
  }
  let encoded = ''
  // Deeply nested or malformed Unicode in ignored subfields can be valid
  // in JS but not representable across the bridge. Use the full checks below.
  if (present) {
    try { encoded = JSON.stringify(selection) } catch { return }
  }
  const offset = nativeBoardMove(side === 'runner', wire, encoded)
  if (offset === unrepresentable) return
  check(offset >= 0, errors[-offset])
  // Preserve the original arrays, optional values and ordering. As in the
  // reference parser, only recognized fields survive a compound break.
  const plan = selection as BoardPlan
  if (plan.breakPlan) {
    const { ice, subs } = plan.breakPlan
    plan.breakPlan = { ice, subs }
  }
  if (plan.gripBreak) {
    const { ice, subs, cards } = plan.gripBreak
    plan.gripBreak = { ice, subs, cards }
  }
  if (plan.archives) {
    const { quote, picks } = plan.archives
    plan.archives = { quote, picks }
  }
  return { key: wire.slice(offset), plan }
}

// Prefixes prevent an older peer ignoring a selection and executing an
// ordinary move. Only the engine can check the plan against the live board.
export function parseMove(side: Side, p: Fields) {
  check(plain(p.key, 256))
  check(p.trashIce === undefined, 'Refresh the game to use the updated install controls.')
  const parsed = parseNative(side, p.key, p)
  if (parsed) return parsed
  const { trashInstalled, breakPlan, discards } = p
  const plan: BoardPlan = {}
  if (trashInstalled !== undefined) {
    check(
      (side === 'corp' || decisionKey.test(p.key)) && p.key !== 'undo' && p.key !== 'free-play' &&
        Array.isArray(trashInstalled) && trashInstalled.every(uid => typeof uid === 'string'),
      'Invalid selection of installed cards',
    )
    plan.trashInstalled = trashInstalled
  }
  const wireKey = p.key
  const prefix = Object.values(movePrefix).find(token => wireKey.startsWith(token)) ?? ''
  const key = wireKey.slice(prefix.length)
  const selective = prefix === movePrefix.break
  const discard = prefix === movePrefix.discard
  const canTarget = decisionKey.test(key) || /^next\/\d+\.[\w-]{43}$/.test(key)
  if (prefix === movePrefix.reverseGroups || p.reverseGroups !== undefined) {
    check(prefix === movePrefix.reverseGroups && p.reverseGroups === true && decisionKey.test(key) &&
      trashInstalled === undefined, 'That action is unavailable')
    plan.reverseGroups = true
  }
  if (prefix === movePrefix.archives || p.archives !== undefined) {
    const archives = p.archives
    check(prefix === movePrefix.archives && side === 'runner' && decisionKey.test(key) &&
      trashInstalled === undefined && isRecord(archives) && typeof archives.quote === 'string' &&
      /^[\w-]{43}$/.test(archives.quote) && Object.keys(archives).length === 2, 'Invalid card selection')
    const { picks } = archives
    check(Array.isArray(picks) && picks.length > 0 && picks.length <= 512 &&
      picks.every(pick => isRecord(pick) && plain(pick.key, 256) && decisionKey.test(pick.key) &&
        (pick.source === undefined || identifier(pick.source)) &&
        Object.keys(pick).every(field => field === 'key' || field === 'source')) &&
      picks[0].key === key && new Set(picks.map(pick => pick.key)).size === picks.length, 'Invalid card selection')
    plan.archives = { quote: archives.quote, picks }
  }
  if (prefix === movePrefix.reviewPrograms || p.reviewPrograms !== undefined) {
    check(prefix === movePrefix.reviewPrograms && side === 'runner' && canTarget &&
      (p.reviewPrograms === true || identifier(p.reviewPrograms)) && trashInstalled === undefined, 'Invalid install plan')
    plan.reviewPrograms = p.reviewPrograms
  }
  if (prefix === movePrefix.fund || p.fundingPlan !== undefined) {
    const split = p.fundingPlan
    check(prefix === movePrefix.fund && decisionKey.test(key) && trashInstalled === undefined &&
      Array.isArray(split) && split.length && split.length <= 512 &&
      split.every(a => isRecord(a) && identifier(a.source) && Number.isSafeInteger(a.amount)), 'Invalid request')
    plan.fundingPlan = split
  }
  if (prefix === movePrefix.keepTurn || p.keepTurnPass !== undefined) {
    check(prefix === movePrefix.keepTurn && p.keepTurnPass === true && decisionKey.test(key) &&
      trashInstalled === undefined, 'Invalid turn pass')
    plan.keepTurnPass = true
  }
  if (prefix === movePrefix.approach || p.passOnApproach !== undefined) {
    check(prefix === movePrefix.approach && p.passOnApproach === true && decisionKey.test(key) &&
      trashInstalled === undefined, 'Invalid approach and pass')
    plan.passOnApproach = true
  }
  if (prefix === movePrefix.run || p.runServer !== undefined) {
    check(prefix === movePrefix.run && side === 'runner' && canTarget && identifier(p.runServer),
      'Invalid run target')
    plan.runServer = p.runServer
  }
  if (prefix === movePrefix.host || p.iceHost !== undefined || p.rigHost !== undefined) {
    const field = p.iceHost !== undefined ? 'iceHost' : 'rigHost'
    const host = p[field]
    check(prefix === movePrefix.host && side === 'runner' && canTarget && identifier(host) &&
      (p.iceHost === undefined || p.rigHost === undefined), 'Invalid install host')
    plan[field] = host
  }
  for (const [field, token] of [['pickKeys', movePrefix.pick], ['orderKeys', movePrefix.order]] as const) {
    const keys = p[field]
    if (prefix !== token && keys === undefined) continue
    check(prefix === token && trashInstalled === undefined && Array.isArray(keys) &&
      keys.length && key === keys[0] && keys.every(k => typeof k === 'string' && decisionKey.test(k)),
      'Invalid card selection')
    plan[field] = keys
  }
  if (discard || discards !== undefined) {
    check(
      discard && canTarget && trashInstalled === undefined &&
        Array.isArray(discards) && discards.every(identifier),
      'Invalid discard selection',
    )
    plan.discards = discards
  }
  if (selective || breakPlan !== undefined) {
    check(
      selective && side === 'runner' && key !== 'undo' && key !== 'free-play' &&
        isRecord(breakPlan) && identifier(breakPlan.ice) &&
        Array.isArray(breakPlan.subs) && breakPlan.subs.every(Number.isSafeInteger),
      'Invalid selection of subroutines',
    )
    plan.breakPlan = { ice: breakPlan.ice, subs: breakPlan.subs }
  }
  if (prefix === movePrefix.gripBreak || p.gripBreak !== undefined) {
    const pick = p.gripBreak
    const pump = decisionKey.test(key) || /^respond\/\d+\.[\w-]{43}$/.test(key)
    check(prefix === movePrefix.gripBreak && side === 'runner' && pump &&
      isRecord(pick) && (pick.ice === undefined || identifier(pick.ice)) &&
      Array.isArray(pick.subs) && pick.subs.every(Number.isSafeInteger) &&
      Array.isArray(pick.cards) && pick.cards.every(identifier), 'Invalid card selection')
    plan.gripBreak = { ice: pick.ice, subs: pick.subs, cards: pick.cards }
  }
  return { key, plan }
}
