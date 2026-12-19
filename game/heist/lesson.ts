import { catalogKey, formatMessage } from '../engine/messageFormat.ts'
import { winCondition } from '../outcomes.ts'
import type { Brief } from '../protocol.ts'
import { breakerSlot, runnerFor, sideboardFor } from './kits.ts'
import { planFor, type IceClass } from './plans.ts'
import { control, systems } from './systems.ts'
import { finaleTurns, timedFinale } from './timing.ts'
import type { Heist } from './model.ts'

const classes: IceClass[] = ['barrier', 'code gate', 'sentry']
const plural = { barrier: 'barriers', 'code gate': 'code gates', sentry: 'sentries' }

export function breakerAdvice(h: Heist, ice: IceClass) {
  return { id: runnerFor(h).breakers[classes.indexOf(ice)], against: plural[ice] }
}

export function missingBreaker(h: Heist, ice = h.dossier?.ice) {
  if (h.job !== 'hq' || !ice || h.gear?.length !== 2) return
  const advice = breakerAdvice(h, ice)
  if (![...h.gear, ...sideboardFor(h)].some(card => breakerSlot(h, card) === advice.id)) return advice
}

// Keep the debrief anchored in the public result. A surviving upgrade or
// a gap in the loadout is an observation, never a guessed cause of defeat.
export function nextLesson(m: Pick<Brief, 'heist' | 'heistReveal' | 'winner' | 'winCondition' | 'reason' | 'score'>, t = formatMessage) {
  const h = m.heist
  const condition = winCondition(m)
  if (!h?.sites || m.winner !== 'corp' || condition === 'concession') return
  if (h.job !== 'hq') {
    if (condition !== 'flatline') return
    return { title: t('Flatline'), text: t('Damage exceeded the cards in your grip. A flatline ends the heist.') }
  }
  if (condition === 'lockdown' && timedFinale(h)) {
    const short = 7 - (m.score?.runner ?? 0)
    return {
      title: t(short === 1 ? 'Lockdown · {0} point short' : 'Lockdown · {0} points short', { 0: short }),
      text: t('The finale ended after {0} Runner turns.', { 0: finaleTurns }),
    }
  }
  const reveal = m.heistReveal
  if (!reveal) return
  const gap = missingBreaker(h, reveal.ice)
  if (gap) return {
    title: t('11 of 15 pieces of ice were {0}', { 0: t(catalogKey(gap.against)) }),
    text: t(h.dossier?.ice
      ? 'Your equipment and six editable cards had no permanent breaker for this class.'
      : 'Your equipment and six editable cards had no permanent breaker for this class. The R&D report was missing.'),
  }
  const plan = planFor({ ...h, dossier: reveal })!
  if (!h.dossier?.plan) return {
    title: t('HQ report missing'), text: t('The Corp’s plan was {0}.', { 0: t(plan.title) }),
  }
  if (condition === 'flatline' && reveal.plan === 'damage') return {
    title: t('Retaliation'), text: t('Six of nine agendas in this deck deal net damage when scored or stolen.'),
  }
  const threat = control(h).corp
  if (reveal.plan === 'assets' && threat.includes('salvage')) {
    const { name } = systems.salvage
    return {
      title: t('Clinic kept {0}', { 0: t(name) }),
      text: t('At the end of your turn, {0} pays the Corp 1₡ per occupied remote.', { 0: t(name) }),
    }
  }
  const lane = threat.includes('index') ? 'R&D' : threat.includes('switchboard') ? 'HQ' : undefined
  if (lane && (m.score?.runner ?? 7) < 5) {
    const power = lane === 'R&D' ? systems.index : systems.switchboard
    return {
      title: t('The Corp kept {0}', { 0: t(power.name) }),
      text: t('Each turn without a {0} breach pays the Corp 1₡ while the upgrade is active.', { 0: t(lane) }),
    }
  }
  if (!h.dossier?.ice)
    return { title: t('R&D report missing'), text: t('The main ice class was {0}.', { 0: t(reveal.ice) }) }
  return undefined
}
