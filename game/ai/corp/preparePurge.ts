import type { Context } from '../context.ts'
import { iceFee } from '../encounters.ts'
import { counters, isAgenda, type Pick, spec } from '../shared.ts'
import { centralDanger, centralExposure } from './centralAccess.ts'
import { scoringDefense } from './defense.ts'
import { withIce } from './hqCover.ts'
import { mirrormorph } from './mirrormorph.ts'
import { afterPurge, virusValue } from './purge.ts'

// A purge needs three clicks. One accelerator can supply the missing
// click, or two if it also earns Mirrormorph's distinct fourth action.
// The paid window after scoring may be the last chance to rez Bass.
function nextAction(x: Context) {
  const { corp, actions, phase, focus } = x.v
  const taken = x.m.mirrorActions ?? []
  if (phase === 'choice')
    return focus?.id === mirrormorph && corp.clicks >= 2 && !taken.includes('purge')
      ? actions.find(a => a.mode === 'action') : undefined
  if (phase !== 'action' && phase !== 'response') return
  if (corp.clicks >= 3) return actions.find(a => a.kind === 'purge')
  if (!corp.clicks || (corp.clicks === 1 && (corp.identity.id !== mirrormorph ||
      corp.identity.suppressed || taken.length !== 2 || taken[0] === taken[1] || taken.includes('purge')))) return
  if (phase === 'response' && x.roots.some(f => f.id === 'bass_ch1r180g4' && f.rezzed && !f.suppressed)) return
  return actions.filter(a => {
    if (a.id === 'bass_ch1r180g4' && (a.kind === 'rez' || a.kind === 'ability'))
      return corp.clicks === 2 || !taken.includes('bass')
    return a.id === 'nanomanagement' && a.kind === 'play' && (corp.clicks === 2 || !taken.includes('operation'))
  }).sort((a, b) => (a.creditCost ?? 0) - (b.creditCost ?? 0))[0]
}

export function preparePurge(x: Context, best: Pick): Pick {
  const { v } = x, { corp } = v
  if (!x.opponent?.list || v.active !== 'corp' || v.run || best.score >= 15 ||
      !v.rig.some(f => counters(f, 'virus') >= 4)) return best
  // Keep the click tools available for known scores. Revisit this
  // after the score and after each optional payment.
  if (x.roots.some(isAgenda) || corp.hand.some(isAgenda) ||
      (x.rd?.[0] && isAgenda({ uid: '', id: x.rd[0] }))) return best
  const action = nextAction(x)
  if (!action || action.key === best.action.key) return best
  const { extra, income, penalty } = virusValue(x)
  if (extra < 4 || penalty || centralExposure(x, 'rd').win < 0.5) return best
  const credits = corp.credits - (action.creditCost ?? 0) + income
  const reset = afterPurge({ ...x, v: { ...v, corp: { ...corp, credits } } })
  const risk = centralDanger(reset)
  if (centralDanger(x) - risk < 0.2) return best
  // Prefer persistent defense when any affordable ice can do nearly
  // as well, including credits earned with the other remaining clicks.
  const rd = x.server('rd')!
  const taken = x.m.mirrorActions ?? []
  const bonus = corp.identity.id === mirrormorph && !corp.identity.suppressed && taken.length === 2 &&
    taken[0] !== taken[1] && !taken.includes('install')
  const cash = corp.credits + Math.max(0, corp.clicks - 1) + Number(bonus)
  for (const f of corp.hand) {
    if (spec(f).type !== 'ice' || cash < rd.ice.length + iceFee(x, f, rd)) continue
    const bank = { ...x, v: { ...v, corp: { ...corp, credits: cash } } }
    const { covered, next } = withIce(bank, rd, f)
    if (scoringDefense(next, covered, next.v.corp.credits).stop || centralDanger(next) - risk < 0.2)
      return best
  }
  return { action, score: best.score, reason: 'Purge before a cheap multiaccess can win the game.' }
}
