import type { Decision } from './api.ts'
import type { Side } from '../types.ts'
import { nativeTurn } from './native.ts'

// Public choices and saved effects retain their names. These short-lived
// commands live only between a completed effect and the next obligation.
const steps = [
  'invalid', 'dealRunner', 'offerCorp', 'raid', 'raidWithMulligan', 'offerRunner',
  'setup', 'begin', 'draw', 'drawAndStop', 'actions', 'stop', 'afterDraw', 'exit',
  'play', 'endActions', 'settle', 'priority', 'combined', 'distinct', 'flatline',
  'pick', 'discard', 'endWindow', 'endHeistTurn', 'expired', 'corp', 'runner', 'prompt', 'select',
] as const

// Private ABI shared with rust/engine/src/flow.rs.
const phase = {
  dealt: 0,
  mulligan: 1,
  started: 2,
  drawn: 3,
  actions: 4,
  resumed: 5,
  cleanup: 6,
  window: 7,
  discarding: 8,
  continuingDiscard: 9,
  extraction: 10,
  ending: 11,
  forced: 12,
} as const
const fact = {
  runner: 1,
  heist: 2,
  raid: 4,
  fixed: 8,
  isolated: 16,
  observed: 32,
  terminal: 64,
  pending: 128,
  split: 256,
  distinct: 512,
  skip: 1024,
  safe: 2048,
  expires: 4096,
  extra: 8192,
  review: 16384,
  replacement: 32768,
  server: 65536,
  manual: 131072,
} as const

function step(at: (typeof phase)[keyof typeof phase], facts: number, hand = 0, limit = 0) {
  const next = steps[nativeTurn!(at, facts, hand, limit)]
  if (!next || next === 'invalid') throw Error('Invalid turn transition')
  return next
}

// Keep unobserved card callbacks lazy. In particular, do not ask about
// flatline prevention on every pick or expire a mission before extraction.
const runner = (side: Side) => side === 'runner' ? fact.runner : 0
export const turnFlow = {
  dealt(side: Side, raid: boolean, fixed: number) {
    if (nativeTurn) return step(phase.dealt, runner(side) | (raid ? fact.raid : 0) | (fixed ? fact.fixed : 0))
    return side === 'corp' ? 'dealRunner' : !raid ? 'offerCorp' : fixed ? 'raidWithMulligan' : 'raid'
  },
  mulligan(side: Side, raid: boolean) {
    if (nativeTurn) return step(phase.mulligan, runner(side) | (raid ? fact.raid : 0))
    return side === 'corp' ? 'offerRunner' : raid ? 'begin' : 'setup'
  },
  started(side: Side, isolated: boolean) {
    if (nativeTurn) return step(phase.started, runner(side) | (isolated ? fact.isolated : 0))
    if (side === 'corp') return isolated ? 'drawAndStop' : 'draw'
    return isolated ? 'stop' : 'actions'
  },
  drawn(observed: boolean) {
    if (nativeTurn) return step(phase.drawn, observed ? fact.observed : 0)
    return observed ? 'afterDraw' : 'actions'
  },
  actions(side: Side, heist: boolean) {
    if (nativeTurn) return step(phase.actions, runner(side) | (heist ? fact.heist : 0))
    return heist && side === 'runner' ? 'exit' : 'play'
  },
  next(resumed: boolean, terminal: boolean, pending: boolean) {
    if (nativeTurn) return step(resumed ? phase.resumed : phase.cleanup, (terminal ? fact.terminal : 0) | (pending ? fact.pending : 0))
    if (resumed && terminal) return 'endActions'
    return pending ? 'settle' : 'play'
  },
  window(split: boolean, distinct: boolean) {
    if (nativeTurn) return step(phase.window, (split ? fact.split : 0) | (distinct ? fact.distinct : 0))
    return !split ? 'combined' : distinct ? 'distinct' : 'priority'
  },
  discard(side: Side, start: boolean, skip: boolean, safe: boolean, hand: number, limit: number, count: number) {
    if (nativeTurn) return step(start ? phase.discarding : phase.continuingDiscard, runner(side) | (skip ? fact.skip : 0) |
      (safe ? fact.safe : 0) | (count ? fact.pending : 0), hand - count, limit)
    if (start && !skip && limit < 0 && side === 'runner' && !safe) return 'flatline'
    if (!skip && hand - count > Math.max(0, limit)) return 'pick'
    return count ? 'discard' : 'endWindow'
  },
  ending(side: Side, heist: boolean, expires: boolean, isolated: boolean, extra: boolean) {
    if (nativeTurn) return step(heist ? phase.extraction : phase.ending, runner(side) | (heist ? fact.heist : 0) |
      (expires ? fact.expires : 0) | (isolated ? fact.isolated : 0) | (extra ? fact.extra : 0))
    if (side === 'runner' && heist) return 'endHeistTurn'
    if (expires) return 'expired'
    if (isolated) return 'stop'
    return side === 'corp' || extra ? 'runner' : 'corp'
  },
  forced(d: Decision, manual: boolean) {
    const option = d.options[0]
    if (nativeTurn) return step(phase.forced, (d.reviewTarget ? fact.review : 0) | (option.replaces?.length ? fact.replacement : 0) |
      (option.serverInstall ? fact.server : 0) | (manual ? fact.manual : 0)) === 'select'
    return !d.reviewTarget && !option.replaces?.length && !option.serverInstall && !manual
  },
}
