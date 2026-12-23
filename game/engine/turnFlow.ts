import type { Decision } from './api.ts'
import type { Side } from '../types.ts'

// Keep unobserved card callbacks lazy. In particular, do not ask about
// flatline prevention on every pick or expire a mission before extraction.
export const turnFlow = {
  dealt(side: Side, raid: boolean, fixed: number) {
    return side === 'corp' ? 'dealRunner' : !raid ? 'offerCorp' : fixed ? 'raidWithMulligan' : 'raid'
  },
  mulligan(side: Side, raid: boolean) {
    return side === 'corp' ? 'offerRunner' : raid ? 'begin' : 'setup'
  },
  started(side: Side, isolated: boolean) {
    if (side === 'corp') return isolated ? 'drawAndStop' : 'draw'
    return isolated ? 'stop' : 'actions'
  },
  drawn(observed: boolean) {
    return observed ? 'afterDraw' : 'actions'
  },
  actions(side: Side, heist: boolean) {
    return heist && side === 'runner' ? 'exit' : 'play'
  },
  next(resumed: boolean, terminal: boolean, pending: boolean) {
    if (resumed && terminal) return 'endActions'
    return pending ? 'settle' : 'play'
  },
  window(split: boolean, distinct: boolean) {
    return !split ? 'combined' : distinct ? 'distinct' : 'priority'
  },
  discard(side: Side, start: boolean, skip: boolean, safe: boolean, hand: number, limit: number, count: number) {
    if (start && !skip && limit < 0 && side === 'runner' && !safe) return 'flatline'
    if (!skip && hand - count > Math.max(0, limit)) return 'pick'
    return count ? 'discard' : 'endWindow'
  },
  ending(side: Side, heist: boolean, expires: boolean, isolated: boolean, extra: boolean) {
    if (side === 'runner' && heist) return 'endHeistTurn'
    if (expires) return 'expired'
    if (isolated) return 'stop'
    return side === 'corp' || extra ? 'runner' : 'corp'
  },
  forced(d: Decision, manual: boolean) {
    const option = d.options[0]
    return !d.reviewTarget && !option.replaces?.length && !option.serverInstall && !manual
  },
}
