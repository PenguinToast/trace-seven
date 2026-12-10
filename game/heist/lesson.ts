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
export function nextLesson(m: Pick<Brief, 'heist' | 'heistReveal' | 'winner' | 'winCondition' | 'reason' | 'score'>) {
  const h = m.heist
  const condition = winCondition(m)
  if (!h?.sites || m.winner !== 'corp' || condition === 'concession') return
  if (h.job !== 'hq') {
    if (condition !== 'flatline') return
    return { title: 'Flatline', text: 'Damage exceeded the cards in your grip. A flatline ends the heist.' }
  }
  if (condition === 'lockdown' && timedFinale(h)) {
    const short = 7 - (m.score?.runner ?? 0)
    return {
      title: 'Lockdown · ' + short + (short === 1 ? ' point' : ' points') + ' short',
      text: 'The finale ended after ' + finaleTurns + ' Runner turns.',
    }
  }
  const reveal = m.heistReveal
  if (!reveal) return
  const gap = missingBreaker(h, reveal.ice)
  if (gap) return {
    title: '11 of 15 pieces of ice were ' + gap.against,
    text: 'Your equipment and six editable cards had no permanent breaker for this class.' +
      (h.dossier?.ice ? '' : ' The R&D report was missing.'),
  }
  const plan = planFor({ ...h, dossier: reveal })!
  if (!h.dossier?.plan) return {
    title: 'HQ report missing', text: 'The Corp’s plan was ' + plan.title + '.',
  }
  if (condition === 'flatline' && reveal.plan === 'damage') return {
    title: 'Retaliation', text: 'Six of nine agendas in this deck deal net damage when scored or stolen.',
  }
  const threat = control(h).corp
  if (reveal.plan === 'assets' && threat.includes('salvage')) {
    const { name } = systems.salvage
    return { title: `Clinic kept ${name}`, text: `At the end of your turn, ${name} pays the Corp 1₡ per occupied remote.` }
  }
  const lane = threat.includes('index') ? 'R&D' : threat.includes('switchboard') ? 'HQ' : undefined
  if (lane && (m.score?.runner ?? 7) < 5) {
    const power = lane === 'R&D' ? 'Index' : 'Switchboard'
    return { title: 'The Corp kept ' + power, text: 'Each turn without a ' + lane + ' breach pays the Corp 1₡ while the upgrade is active.' }
  }
  if (!h.dossier?.ice)
    return { title: 'R&D report missing', text: 'The main ice class was ' + reveal.ice + '.' }
  return undefined
}
