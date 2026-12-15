import { movePrefix, type BoardPlan } from '../protocol.ts'
import { boardEvents } from '../engine/logWindow.ts'
import type { Action, Side, View } from '../types.ts'
import { check, identifier, isRecord, plain, type Fields } from './validation.ts'

// Prefixes prevent an older peer ignoring a selection and executing an
// ordinary move. Only the engine can check the plan against the live board.
export function parseMove(side: Side, p: Fields) {
  check(plain(p.key, 128))
  check(p.trashIce === undefined, 'Refresh the game to use the updated install controls.')
  const { trashInstalled, breakPlan, discards } = p
  const plan: BoardPlan = {}
  if (trashInstalled !== undefined) {
    check(
      (side === 'corp' || /^\d+\.\d+$/.test(p.key)) && p.key !== 'undo' && p.key !== 'free-play' &&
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
  const canTarget = /^\d+\.\d+$/.test(key) || /^next\/\d+\.[\w-]{43}$/.test(key)
  if (prefix === movePrefix.reviewPrograms || p.reviewPrograms !== undefined) {
    check(prefix === movePrefix.reviewPrograms && side === 'runner' && canTarget &&
      (p.reviewPrograms === true || identifier(p.reviewPrograms)) && trashInstalled === undefined, 'Invalid install plan')
    plan.reviewPrograms = p.reviewPrograms
  }
  if (prefix === movePrefix.fund || p.fundingPlan !== undefined) {
    const split = p.fundingPlan
    check(prefix === movePrefix.fund && /^\d+\.\d+$/.test(key) && trashInstalled === undefined &&
      Array.isArray(split) && split.length && split.length <= 512 &&
      split.every(a => isRecord(a) && identifier(a.source) && Number.isSafeInteger(a.amount)), 'Invalid request')
    plan.fundingPlan = split
  }
  if (prefix === movePrefix.keepTurn || p.keepTurnPass !== undefined) {
    check(prefix === movePrefix.keepTurn && p.keepTurnPass === true && /^\d+\.\d+$/.test(key) &&
      trashInstalled === undefined, 'Invalid turn pass')
    plan.keepTurnPass = true
  }
  if (prefix === movePrefix.approach || p.passOnApproach !== undefined) {
    check(prefix === movePrefix.approach && p.passOnApproach === true && /^\d+\.\d+$/.test(key) &&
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
      keys.length && key === keys[0] && keys.every(k => typeof k === 'string' && /^\d+\.\d+$/.test(k)),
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
    const pump = /^\d+\.\d+$/.test(key) || /^respond\/\d+\.[\w-]{43}$/.test(key)
    check(prefix === movePrefix.gripBreak && side === 'runner' && pump &&
      isRecord(pick) && (pick.ice === undefined || identifier(pick.ice)) &&
      Array.isArray(pick.subs) && pick.subs.every(Number.isSafeInteger) &&
      Array.isArray(pick.cards) && pick.cards.every(identifier), 'Invalid card selection')
    plan.gripBreak = { ice: pick.ice, subs: pick.subs, cards: pick.cards }
  }
  return { key, plan }
}

export function checkTargetCard(play: Action | undefined, { runServer, iceHost, rigHost }: BoardPlan): asserts play is Action {
  check(play?.card, 'Choose a card to play.')
  if (runServer) check(play.runTargets?.includes(runServer), 'That card cannot run this server.')
  else if (rigHost) check(play.rigHosts?.some(h => h.uid === rigHost), 'That card cannot be hosted here.')
  else check(iceHost && play.iceHosts?.includes(iceHost), 'That card cannot be hosted on this ice.')
}

export function targetFollowUp(before: View, next: View, play: Action, { runServer, iceHost, rigHost }: BoardPlan) {
  if (next.run || next.focus?.uid !== play.card) return
  if (runServer && (next.runSource?.uid !== play.card ||
      boardEvents(before, next).some(e => e.kind === 'run' && e.start))) return
  const choices = next.actions.filter(a => runServer
    ? a.pickPurpose === 'run' && a.mode === runServer
    : a.pickPurpose === (rigHost ? 'host' : 'hostOnIce') && a.card === (rigHost ?? iceHost))
  if (choices.length === 1) return choices[0].key
}
