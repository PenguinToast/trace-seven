// The point names match existing interruption records. Only transient
// facts cross the synchronous ABI with rust/engine/src/run/mod.rs.
import type { Game, Site } from './api.ts'
import { nativeRun } from './native.ts'

const points = {
  runStart: 0, initiation: 1, nextIce: 2, approachIce: 3, 'approach-ice': 4,
  encounter: 5, passing: 6, passIce: 7, movement: 8, continue: 9, 'jack-out': 10,
  jackOut: 11, inward: 12, 'approach-server': 13, beforeApproach: 14, approachServer: 15,
  reach: 16, retargeted: 17, afterSuccess: 18, replaceBreach: 19, finish: 20,
  unsuccessful: 21, heist: 22, runEnd: 23, outside: 24,
}
const steps = [
  'initiate', 'advance', 'approach', 'rez', 'encounter', 'innermost', 'pass', 'leave',
  'passOne', 'passAll', 'unprotected', 'movement', 'ask', 'commit', 'jackOut', 'inward',
  'serverWindow', 'beforeApproach', 'approachServer', 'reach', 'hq', 'rd', 'suppress',
  'succeed', 'replace', 'breach', 'finish', 'neutral', 'failure', 'heist', 'end',
  'resumeOuterRun', 'redirect', 'defer',
] as const

export type RunPoint = keyof typeof points
type Step = typeof steps[number]
const words = nativeRun && new Float64Array(19)

export function runStep(point: RunPoint, g: Game, site?: Site): Step {
  const r = g.run!, f = r.flags
  if (nativeRun && words) {
    words[0] = +r.ended
    words[1] = +!!f.redirected
    words[2] = r.position
    // Keep a dedicated slot per fact but skip reads for unrelated phases.
    switch (point) {
      case 'approach-ice': words[3] = +!!r.ice?.rezzed; break
      case 'passing': words[4] = +(r.ice?.zone === 'installed'); break
      case 'passIce': words[5] = +(site?.id === r.server); break
      case 'nextIce': {
        const ice = site?.ice[r.position - 1]
        words[6] = +!!ice
        words[7] = +!!ice?.rezzed
        words[8] = +!!f.redirectEncounter
        break
      }
      case 'approachServer': words[9] = +!!(f.encounterInnermost && site?.ice[0]?.rezzed); break
      case 'movement': words[10] = +(g.priorityIntent?.window === 'movement' && g.priorityIntent.state === 'queued'); break
      case 'reach':
        words[11] = +!!f.noSuccess
        words[12] = +!!f.successHQ
        words[13] = +!!f.successRD
        break
      case 'retargeted': words[11] = +!!f.noSuccess; break
      case 'afterSuccess': case 'replaceBreach':
        words[14] = +r.successful
        words[15] = +!!f.noBreach
        break
      case 'finish':
        words[5] = +(site?.id === r.server)
        words[14] = +r.successful
        words[16] = +!!f.reachedServer
        words[17] = +!!g.heistEffects
        break
      case 'unsuccessful': words[17] = +!!g.heistEffects; break
      case 'outside': words[18] = +!!f.forcedDepth; break
    }
    if (nativeRun(points[point], words, words.length) || !steps[words[0]]) throw Error('Invalid run transition')
    return steps[words[0]]
  }

  // Node and the browser run the same effect callbacks with this reference
  // policy. Re-evaluate after every nested event and every priority window.
  const advance = r.ended ? 'finish' : 'advance'
  switch (point) {
    case 'outside': return f.forcedDepth ? 'defer' : 'redirect'
    case 'runStart': return 'initiate'
    case 'initiation': return advance
    case 'nextIce': {
      const next = site?.ice[r.position - 1]
      if (!next) return 'unprotected'
      return f.redirectEncounter ? next.rezzed ? 'encounter' : 'pass' : 'approach'
    }
    case 'approachIce': return 'rez'
    case 'approach-ice': case 'encounter':
      if (r.ended || f.redirected) return advance
      return point === 'approach-ice' && r.ice?.rezzed ? 'encounter' : 'pass'
    case 'passing':
      if (r.ice?.zone !== 'installed') return 'leave'
      return r.position === 1 ? 'passAll' : 'passOne'
    case 'passIce': return f.redirected || site?.id !== r.server ? advance : 'movement'
    case 'movement':
      if (r.ended || f.redirected) return advance
      return g.priorityIntent?.window === 'movement' && g.priorityIntent.state === 'queued' ? 'commit' : 'ask'
    case 'jack-out': return 'jackOut'
    case 'continue': case 'jackOut':
      if (r.ended) return 'finish'
      return r.position > 1 ? 'inward' : 'serverWindow'
    case 'inward': case 'approach-server': case 'beforeApproach': case 'approachServer':
      if (point === 'approachServer' && !r.ended && !f.redirected && f.encounterInnermost && site?.ice[0]?.rezzed) return 'innermost'
      if (r.ended || f.redirected || r.position) return advance
      if (point === 'beforeApproach') return 'approachServer'
      return point === 'approachServer' ? 'reach' : 'beforeApproach'
    case 'reach': case 'retargeted':
      if (f.noSuccess) return 'suppress'
      if (point === 'reach' && (f.successHQ || f.successRD)) return f.successRD ? 'rd' : 'hq'
      return 'succeed'
    case 'afterSuccess': case 'replaceBreach':
      if (r.ended || f.noBreach) return 'finish'
      return point === 'afterSuccess' && r.successful ? 'replace' : 'breach'
    case 'finish':
      if (!r.successful) return f.reachedServer || site?.id !== r.server ? 'neutral' : 'failure'
      return g.heistEffects ? 'heist' : 'end'
    case 'unsuccessful': return g.heistEffects ? 'heist' : 'end'
    case 'heist': return 'end'
    case 'runEnd': return 'resumeOuterRun'
  }
}
