import type { Game, Site } from './api.ts'

export type RunPoint =
  | 'runStart' | 'initiation' | 'nextIce' | 'approachIce' | 'approach-ice' | 'encounter' | 'passing'
  | 'passIce' | 'movement' | 'continue' | 'jack-out' | 'jackOut' | 'inward' | 'approach-server'
  | 'beforeApproach' | 'approachServer' | 'reach' | 'retargeted' | 'afterSuccess' | 'replaceBreach'
  | 'finish' | 'unsuccessful' | 'heist' | 'runEnd' | 'outside'
type Step =
  | 'initiate' | 'advance' | 'approach' | 'rez' | 'encounter' | 'innermost' | 'pass' | 'leave'
  | 'passOne' | 'passAll' | 'unprotected' | 'movement' | 'ask' | 'commit' | 'jackOut' | 'inward'
  | 'serverWindow' | 'beforeApproach' | 'approachServer' | 'reach' | 'hq' | 'rd' | 'suppress'
  | 'succeed' | 'replace' | 'breach' | 'finish' | 'neutral' | 'failure' | 'heist' | 'end'
  | 'resumeOuterRun' | 'redirect' | 'defer'

export function runStep(point: RunPoint, g: Game, site?: Site): Step {
  const r = g.run!, f = r.flags

  // Re-evaluate after every nested event and every priority window.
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
