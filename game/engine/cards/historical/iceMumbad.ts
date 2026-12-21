import { devaFinish } from '../shared/swapProgram.ts'
import * as L from '../../logMessages.ts'
import { activated, needCards } from '../../activated.ts'
import { termsOffer } from '../../actionTerms.ts'
import { duringRun, includesBreakFees, type CardContext, type Definition, type Effect, type Flow, type Game, type Piece } from '../../api.ts'
import { needStrength, breakTargetReason, customBreakFee } from '../../breakRequirements.ts'
import { ask, cardRule } from '../../effects.ts'
import { risk } from '../../encounterData.ts'
import { namedSub } from '../../encounterSubs.ts'
import { cardName, labeled, msg } from '../../messages.ts'
import { needPayment } from '../../requirements.ts'
import { paidTrap } from '../shared/assets.ts'
import { link, psi } from '../shared/events.ts'
import { arrow, bounce, breaker, core, eligible, encounterOnAccess, end, eSub, grantSub, iceSubtypes, tag } from '../shared/ice.ts'
import { selectCards } from '../shared/selection.ts'
import { copySub } from './iceSanSan.ts'
import { traced } from './traced.ts'

const hound = traced('news_hound', { base: 3, success: tag(), consequenceMessage: msg('Give the Runner 1 tag.') })
const houndTrace = namedSub(['news_hound', 'trace'], {
  ...labeled(msg('Trace[3]. If successful, give the Runner 1 tag.')), effect: (hound.subs as Effect[])[0],
})
const brainstorm = namedSub(['brainstorm', 'core'], { ...labeled(msg('Do 1 core damage')), effect: core(), native: false, origin: 'run' })
const vikram = { base: 4, consequenceMessage: msg('Do 1 core damage'), success: core() }
const magnet = ask({ card: 'magnet', choose: 'hosted-program' },
  ({ g, p }: CardContext) => g.pick('corp', msg('Choose a new host'), eligible(g, 'program').filter(q => q.host?.card.type === 'ice'), false, p),
  function*({ g, p }, q): Flow { if (q) g.rehost(p, q, p) })
const harvest = selectCards('harvester', ({ g, p }: CardContext) => ({
  side: 'runner', focus: p, pieces: g.runner.hand, count: Math.max(0, g.runner.hand.length - g.handSize('runner')), verb: 'Discard', prompt: cardName(p)
}), function*({ g }, cards): Flow {
  for (const q of cards) g.move(q, 'discard')
  if (cards.length) yield* g.emit('discard')
})
const harvested = cardRule('harvester', harvest, child => child.draw)
const drawDiscard = arrow((g, p) => harvested.resolve({ g, p }, g.draw('runner', 3)), child => !!child.card || child.choice === 'select-cards' || child.event === 'discard')
const tax: Effect = function*(g) { if (duringRun(g)) g.run!.flags.breakTax = (g.run!.flags.breakTax || 0) + 1 }
export const iceMumbad: Record<string, Definition> = {
  archangel: {
    revealFromRD: true, when: { access: (_g, p) => p.zone !== 'discard' }, access: paidTrap('archangel', 3),
    ambush: encounterOnAccess,
    ...traced('archangel', { base: 6, success: bounce, consequenceMessage: msg('Return an installed card to the grip') })
  },
  news_hound: {
    traces: hound.traces, previewSubs: [houndTrace.effect, end], printedSubs: () => [houndTrace],
    subs: g => g.activeCards().some(q => g.subtype(q, 'current')) ? [houndTrace, eSub] : [houndTrace]
  },
  tl_dr: { subs: [function*(g) { if (duringRun(g)) g.run!.flags.doubleNext = (g.run!.flags.doubleNext || 0) + 1 }] },
  vikram_1_0: { iceBreakCost: -1, ...traced('vikram_1_0', function*(g) { if (duringRun(g)) g.run!.flags.noPrograms = 1 }, vikram, vikram) },
  interrupt_0: { subs: [tax, tax] },
  harvester: { subs: [drawDiscard, drawDiscard] },
  bailiff: {
    subs: [end], when: { break: (g, p) => g.run?.ice === p }, on: {
      break: function*(g) {
        const r = g.run!, count = r.subs.filter(s => s.broken).length
        g.gain('corp', count - (r.boosts.bailiff || 0))
        r.boosts.bailiff = count
      }
    }
  },
  brainstorm: {
    previewSubs: [brainstorm.effect], subs: [], encounter: function*(g, p) {
      for (let n = g.runner.hand.length; n > 0; n--)grantSub(g, p, brainstorm)
    }
  },
  ravana_1_0: { iceBreakCost: -1, copySubtype: 'bioroid', subs: [copySub, copySub] },
  upayoga: {
    copySubtype: 'psi', subs: [arrow(psi('upayoga'), child => child.mechanic === 'psi' || child.choice === 'bid'), copySub],
    psi: {
      match: msg('Run continues'), differ: L.text('Runner loses {credits}', { credits: L.credits(2) }), resolve: function*({ g }, different) {
        if (different) g.gain('runner', -Math.min(2, g.runner.credits))
      }
    }
  },
  chetana: {
    subs: [function*(g) { g.gain('runner', 2); g.gain('corp', 2) }, arrow(psi('chetana'), child => child.mechanic === 'psi' || child.choice === 'bid' || child.damage)],
    psi: {
      match: msg('Run continues'), differ: msg('Deal {0} net damage', 'X'), resolve: function*({ g, p }, different) {
        if (different) yield* g.damage(g.runner.hand.length, 'net', p)
      }
    }
  },
  waiver: traced('waiver', {
    base: 5, margin: true, consequenceMessage: msg('Reveal the grip and trash {0} card?', 'X'),
    success: risk({ trash: true }, function*(g) {
      g.revealCards('runner', g.runner.hand)
      yield* g.trashMany(g.runner.hand.filter(q => (q.card.cost ?? 0) <= g.flags.traceMargin), 'corp')
    })
  }),
  magnet: { suppressHosted: true, rez: (g, p) => magnet({ g, p }), subs: [end] },
}

const cloud = (type: string): Definition => ({ ...breaker(type, 2, 999, 2, 3), memoryWaived: g => link(g) >= 2 })
const returnStack = ask({ card: 'brahman', choose: 'program-to-stack' },
  ({ g, p }: CardContext) => g.pick('runner', msg('Return a card to the top of your stack'),
    eligible(g, 'program').filter(q => !g.subtype(q, 'virus')), false, p),
  function*({ g }, q): Flow { if (q) yield* g.uninstall(q, 'deck') })
const devaGrip = (g: Game) => g.runner.hand.filter(q => g.subtype(q, 'deva'))
const devaTarget = ask({ mechanic: 'ice', choose: 'deva-from-grip' },
  ({ g, p }: CardContext) => g.pick('runner', msg('Swap'), devaGrip(g), false, p),
  function*({ g, p }, q): Flow {
    if (q) yield* devaFinish.resolve({ g, p, q, host: p.host }, g.fund('runner', 2, { purpose: 'ability', target: p }))
  })
const swap = termsOffer({ effect: msg('Swap'), cost: msg('{0}₡', 2) })
const deva = (allows: (g: Game, ice: Piece) => boolean): Definition => ({
  ...breaker('all', 1, 1, 1, 1), breakTarget: (g, _p, t) => allows(g, t) ? undefined : msg('Breaking is prevented.'),
  abilities: activated({ terms: swap.terms, need: (g, p) => needCards(devaGrip(g), msg('Grip')) ?? needPayment(g, 'runner', 2, 'ability', p) },
    (g, p) => [{ kind: 'ability', ...swap, creditCost: 2, exec: () => devaTarget({ g, p }) }]),
})
const hungry = cardRule('endless_hunger', function*({ g, p }: CardContext): Flow { yield* g.breakSubs(p, 1) },
  (child, { g, p }) => child.trash || !!(child.funding?.purpose === 'ability' && child.funding.trashCost &&
    child.pays('runner', p, customBreakFee(g, p), 'ability')))
const food = ask({ card: 'endless_hunger', choose: 'installed-card' },
  ({ g, p }: CardContext) => g.pick('runner', msg('Trash an installed Runner card'), g.installed('runner'), false, p, { purpose: 'trash' }),
  function*(data, q): Flow {
    if (!q) return
    const { g, p } = data, fee = customBreakFee(g, p)
    yield* hungry.resolve(data, fee ? g.fund('runner', fee, { purpose: 'ability', target: p, trashCost: q }) : g.trashAsCost(q))
  })
const hunger = (fee: number) => {
  const trash = msg('Trash an installed Runner card')
  return termsOffer({ effect: msg('Break {0}', 1), cost: fee ? msg('{0}₡ + {1}', fee, trash) : trash, detail: msg('End the run.') })
}
export const breakersMumbad: Record<string, Definition> = {
  gs_striker_m1: cloud('code gate'), gs_shrike_m2: cloud('sentry'), gs_sherman_m3: cloud('barrier'),
  endless_hunger: {
    onlyEndSub: true, trashesForPayment: true,
    abilities: activated({
      publicTerms: (g, p) => hunger(customBreakFee(g, p)).terms, kind: 'break', need: (g, p, _s, phase) =>
        breakTargetReason(g, p, { type: 'all' }, phase) ??
        (g.run!.subs.some(s => s.effect === end && !s.broken && !s.fired) ? undefined : msg('No subroutines left to break.')),
      breakCost: (g, p) => needStrength(g, p) ?? needPayment(g, 'runner', customBreakFee(g, p), 'ability', p),
    },
      (g, p) => {
        const fee = customBreakFee(g, p)
        return [{ kind: 'ability', ...hunger(fee), ...(fee && { creditCost: fee, [includesBreakFees]: true }),
          breakCount: 1, exec: () => food({ g, p }) }]
      })
  },
  mongoose: {
    breakTarget: (g, p, t) => g.run?.flags[p.uid] && !g.run.flags[p.uid + t.uid] ? msg('Breaking is prevented.') : undefined,
    breaker: { ...breaker('sentry', 1, 2, 2, 2).breaker!, onBreak: function*(g, p, t) { if (t) g.run!.flags[p.uid] = g.run!.flags[p.uid + t.uid] = 1 } },
  },
  sadyojata: deva((g, t) => iceSubtypes(g, t).length >= 3),
  vamadeva: deva((g, t) => g.subs(t).length === 1),
  aghora: deva((_g, t) => (t.card.cost ?? 0) >= 5),
  brahman: { ...breaker('all', 1, 2, 2, 1), when: { encounterEnd: (g, p) => !!g.run?.subs.some(s => s.broken && s.by === p) }, on: { encounterEnd: (g, p) => returnStack({ g, p }) } },
  ankusa: {
    ...breaker('barrier', 2, 1, 1, 1), when: { fullBreak: (g, p, t) => p === t && !!g.run?.ice && g.subtype(g.run.ice, 'barrier') },
    on: { fullBreak: function*(g) {
      const ice = g.run!.ice!
      if (ice.zone === 'installed') yield* g.uninstall(ice, 'hand')
    } }
  },
}
