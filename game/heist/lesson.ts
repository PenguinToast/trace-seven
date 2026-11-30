import { cards } from '../catalog.ts'
import type { Brief } from '../protocol.ts'
import { runnerFor, sideboardFor } from './kits.ts'
import { planFor, type IceClass } from './plans.ts'
import { control } from './systems.ts'
import type { Heist } from './model.ts'

const classes: IceClass[] = ['barrier', 'code gate', 'sentry']
const plural = { barrier: 'barriers', 'code gate': 'code gates', sentry: 'sentries' }

export function missingBreaker(h: Heist, ice = h.dossier?.ice) {
  if (h.job !== 'hq' || !ice || h.gear?.length !== 2) return
  const id = runnerFor(h).breakers[classes.indexOf(ice)]
  if (!h.gear.includes(id)) return { id, against: plural[ice] }
}

// Use only the reports, loadout, outcome and public systems recorded on the
// completed match. They justify a different choice, never a cause of death.
export function nextLesson(m: Pick<Brief, 'heist' | 'heistReveal' | 'winner' | 'reason' | 'score'>) {
  const h = m.heist
  if (!h?.sites || m.winner !== 'corp' || m.reason === 'Concession') return
  if (h.job !== 'hq') {
    if (m.reason !== 'Flatline') return
    return { title: 'Keep a card in reserve', text: 'Damage hits the cards in your grip. Draw before another risky run. A missed deadline still lets you continue the heist.' }
  }
  const reveal = m.heistReveal
  if (!reveal) return
  const gap = missingBreaker(h, reveal.ice)
  if (gap) {
    const scout = h.dossier?.ice ? 'Your starting tools didn’t cover them.' : 'Scout R&D in a raid to spot them before choosing tools.'
    return { title: '11 of 15 pieces of ice were ' + gap.against, text: scout + ' Against ' + gap.against + ', try ' + cards[gap.id].title + '.' }
  }
  if (!h.dossier?.plan) return {
    title: 'Scout the Corp at HQ', text: 'A raid breach at HQ would have revealed ' + planFor({ ...h, dossier: reveal })!.title + ' before you picked your finale equipment.',
  }
  if (m.reason === 'Flatline' && reveal.plan === 'damage') {
    const protectedGrip = sideboardFor(h).includes('airbladex_jsrf_ed')
    return { title: 'Surviving Retaliation', text: protectedGrip
      ? 'AirbladeX can prevent damage during runs. Leave cards in your grip for damage when the Corp scores, too.'
      : 'Try the Protect preset. AirbladeX can prevent damage on a run. Keep cards in your grip for damage when the Corp scores.' }
  }
  const threat = control(h).corp
  if (reveal.plan === 'assets' && threat.includes('salvage'))
    return { title: 'Clinic kept Salvage', text: 'Occupied remotes paid the Corp each turn. Raid the Salvage site next time. A safe exit shuts it off.' }
  const lane = threat.includes('index') ? 'R&D' : threat.includes('switchboard') ? 'HQ' : undefined
  if (lane && (m.score?.runner ?? 7) < 5) {
    const power = lane === 'R&D' ? 'Index' : 'Switchboard'
    return { title: 'The Corp kept ' + power, text: 'Each turn you missed ' + lane + ', the Corp earned 1 credit. If ' + power + ' appears again, raid its site or push ' + lane + ' for agendas.' }
  }
  if (!h.dossier?.ice)
    return { title: 'Scout the ice at R&D', text: 'Breach R&D during a raid to see the main ice class before you choose your two starting tools.' }
  const plan = planFor({ ...h, dossier: reveal })!
  return { title: 'Against ' + plan.title, text: plan.summary }
}
