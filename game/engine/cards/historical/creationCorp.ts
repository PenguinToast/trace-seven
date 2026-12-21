import { needCounter, needUnused } from '../../activated.ts'
import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { describeSub, replacementSub } from '../../encounterSubs.ts'
import type { Match } from '../../match.ts'
import { cardName, joinMessages, labeled, msg } from '../../messages.ts'
import { needPayment } from '../../requirements.ts'
import { canRez } from '../../rez.ts'
import { ability, adv, cashOut, atStart, power } from '../shared/assets.ts'
import { passAllRez } from '../shared/corpTiming.ts'
import { addCounters } from '../shared/counters.ts'
import { C, ice } from '../shared/events.ts'
import { derez } from '../shared/extras.ts'
import { gain, opMoney } from '../shared/gateway.ts'

type Target = CardContext & { t: Piece }
type Next = CardContext & { remaining: number }
const nextDesign = cardRule('next_design_guarding_the_net', function* (data: Next): Flow {
  return yield* chooseIce(data)
}, child => child.install)
const nextDestination = ask({ card: 'next_design_guarding_the_net', choose: 'server' },
  ({ g, t }: Next & Target) => g.installDestination(t, msg('Where should {0} be installed?', cardName(t)),
    g.installServers(t).filter(s => !g.servers.find(q => q.id === s.id)?.ice.length)),
  ({ g, p, t, remaining }, server) => nextDesign.resolve({ g, p, remaining: remaining - 1 }, g.install(t, server)))
const chooseIce = ask({ card: 'next_design_guarding_the_net', choose: 'ice' },
  ({ g, p, remaining }: Next) => g.pick(C, msg('Choose a card to install'), remaining ? g.corp.hand.filter(ice) : [],
    true, p, { purpose: 'install' }),
  function* (data, t): Flow {
    if (t) return yield* nextDestination({ ...data, t })
    if (data.g.corp.hand.length < 5) return yield* data.g.draw(C, 5 - data.g.corp.hand.length)
  })

const efficiency = cardRule('bioroid_efficiency_research', function* ({ g, p, t, attach }: Target & { attach: boolean }): Flow {
  if (attach && t.rezzed) g.host(t, p)
  if (!attach && t.rezzed) return yield* derez(g, t, p)
}, child => child.rez || child.trash)
const efficiencyPick = ask({ card: 'bioroid_efficiency_research', choose: 'host' },
  ({ g, p }: CardContext) => g.pick(C, msg('Rez a piece of ice for free'), g.installed(C)
    .filter(t => ice(t) && t.card.subtypes.includes('bioroid') && canRez(g as Match, t, Infinity)), false, p),
  function* ({ g, p }, t): Flow {
    if (t) return yield* efficiency.resolve({ g, p, t, attach: true }, g.rez(t, Infinity))
  })

const levy = cardRule('levy_university', ({ g, p }: CardContext) => levyPick({ g, p }), child => child.paying)
const levyPick = ask({ card: 'levy_university', choose: 'search' },
  ({ g, p }: CardContext) => g.pick(C, msg('Reveal ice and add it to HQ'), g.corp.deck.filter(ice), true, p,
    { verb: 'To HQ', declineLabel: 'Shuffle only' }),
  function* ({ g }, t): Flow {
    if (t) { g.revealCards(C, [t]); g.move(t, 'hand') }
    g.shuffle(C)
  })

const protectedArrows = (g: Game) => g.run!.subs.flatMap((_, index) =>
  g.run!.boosts['breaking:' + index] ? [index] : [])
const protectArrow = ask({ card: 'tyrs_hand', choose: 'protect-arrow' },
  ({ g, p }: CardContext) => {
    const run = g.run!
    return g.choose(C, msg('Prevent'), [
      ...protectedArrows(g).map(index => {
        const detail = describeSub(replacementSub(g) ?? run.subs[index], run.flags.noEtr).labelMessage
        return {
          value: index, protectSub: index, ...labeled(detail),
          terms: {
            cost: msg('Trash this card'),
            effect: joinMessages([msg('Protect'), msg('Subroutine {0}', index + 1)]),
            detail,
          },
        }
      }),
      { value: 'decline', ...labeled(msg('Decline')) },
    ], p)
  },
  function* ({ g, p }, i): Flow {
    const index = protectedArrows(g)[i]
    if (index === undefined) return
    g.run!.boosts['breaking:' + index] = 0
    return yield* g.trash(p)
  })
const tyr = cardRule('tyrs_hand', function* (data: CardContext): Flow {
  if (data.p.rezzed) return yield* protectArrow(data)
}, child => child.rez)
const rezTyr = ask({ card: 'tyrs_hand', choose: 'rez' },
  ({ g, p }: CardContext) => g.yes(C, msg('Rez {0}', cardName(p)), p, 'optional'),
  function* (data, yes): Flow {
    if (yes) return yield* tyr.resolve(data, data.g.rez(data.p))
  })

const awakening = cardRule('awakening_center', function* ({ g, p, t }: Target): Flow {
  if (!t.rezzed || !g.run) return
  const delayed = p.snapshot({ marks: { ['awakened:' + t.uid]: 1 } })
  ;(g.run.deferred ??= []).push(delayed)
  return yield* g.encounterIce(t)
}, child => child.rez)
const awakenIce = ask({ card: 'awakening_center', choose: 'rez-hosted' },
  ({ g, p }: CardContext) => g.pick(C, msg('Choose ice'), g.hosted(p).filter(t => canRez(g as Match, t, 7)), true, p, { verb: 'Rez' }),
  function* ({ g, p }, t): Flow {
    if (t) return yield* awakening.resolve({ g, p, t }, g.rez(t, 7))
  })
const awakened = (g: Game, p: Piece) => g.installed(C).find(t => p.marks['awakened:' + t.uid])

export const creationCorp: Record<string, Definition> = {
  cerebral_imaging_infinite_frontiers: { ai: { handSizeFromCredits: true }, mod: { handSize: g => g.corp.credits - 5 } },
  custom_biotics_engineered_for_success: {}, // Deck construction only.
  next_design_guarding_the_net: { on: { setup: (g, p) => chooseIce({ g, p, remaining: 3 }) } },
  director_haas: { mod: { clicks: () => 1 }, trash: function* (g, p) {
    if (p.marks.accessTrash) g.addToScore(p, 'runner', 2)
  } },
  alix_t4lb07: {
    when: { install: (_g, _p, t) => t?.owner === C }, on: { install: power },
    abilities: cashOut(1, p => 2 * (p.counters.power || 0)),
  },
  haas_arcology_ai: {
    advanceable: true, advanceUnrezzedOnly: true,
    abilities: ability({ cost: msg('Spend {0} advancement counters', 1), effect: msg('Gain 2 clicks') }, msg('Gain 2 clicks'), 1,
      function* (g, p) { addCounters(g, p, 'advancement', -1); g.changeClicks(C, 2, p) },
      (g, p) => needUnused(g, p) ?? needCounter(p, 'advancement')),
  },
  thomas_haas: { advanceable: true, abilities: cashOut(0, p => adv(p) * 2) },
  bioroid_efficiency_research: {
    hostedCondition: true, play: (g, p) => efficiencyPick({ g, p }),
    when: { fullBreak: (g, p) => !!p.host && p.host === g.run?.ice },
    on: { fullBreak: (g, p) => efficiency.resolve({ g, p, t: p.host!, attach: false }, g.trash(p)) },
  },
  successful_demonstration: {
    remembersRuns: true, playRestriction: g => g.flags.lastRuns > (g.flags.lastSuccess || 0) + (g.flags.lastNeutralRuns || 0) ? undefined
      : msg('Requires an unsuccessful run last turn.'), ...opMoney(7),
  },
  awakening_center: {
    ...passAllRez,
    mod: { canHostIce: (g, _p, t) => +(!!t && g.subtype(t, 'bioroid')) },
    installsIceOnSelf: t => t.card.subtypes.includes('bioroid'),
    when: { passAllIce: (g, p) => g.run?.server === p.server, runEnd: (g, p) => !!awakened(g, p) },
    on: { passAllIce: (g, p) => awakenIce({ g, p }), runEnd: function* (g, p) {
      const t = awakened(g, p)
      if (t) return yield* g.trash(t)
    } },
  },
  tyrs_hand: {
    rezBeforeBreak: true, when: { beforeBreak: (g, p, t) => !!t && t.server === p.server && g.subtype(t, 'bioroid') },
    on: { beforeBreak: function* (g, p): Flow {
      if (!protectedArrows(g).length) return
      if (p.rezzed) return yield* protectArrow({ g, p })
      if (canRez(g as Match, p)) return yield* rezTyr({ g, p })
    } },
  },
  levy_university: {
    abilities: ability({ cost: msg('Pay {0}₡', 1), effect: msg('Reveal ice and add it to HQ') }, msg('Search R&D for ice'), 1,
      (g, p) => levy.resolve({ g, p }, g.fund(C, 1, { purpose: 'ability', target: p })), (g, p) => needPayment(g, C, 1, 'ability', p)),
  },
  server_diagnostics: {
    when: { ...atStart(gain(2)).when, install: (_g, _p, t) => !!t && ice(t) },
    on: { turnStart: gain(2), install: (g, p) => g.trash(p) },
  },
}
