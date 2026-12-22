import { hostedCredits } from '../shared/hostedCredits.ts'
import { psiEffect } from '../shared/psi.ts'
import type { CardContext, Definition, Effect, Game, Piece } from '../../api.ts'
import { needRun } from '../../activated.ts'
import { ask } from '../../effects.ts'
import { namedSub } from '../../encounterSubs.ts'
import * as L from '../../logMessages.ts'
import { cardName, joinMessages, labeled, msg } from '../../messages.ts'
import { canAdvance } from '../../pieces.ts'
import { isTagged } from '../../requirements.ts'
import { identityAbility } from '../shared/characters.ts'
import { addCounters, spentAgenda } from '../shared/counters.ts'
import { C, R, psi } from '../shared/events.ts'
import { agendaTarget, derez, paid } from '../shared/extras.ts'
import { grantSub, net } from '../shared/ice.ts'

const hopper = ask(
  { card: 'advanced_concept_hopper', choose: 'run-income' },
  ({ g, p }: CardContext) =>
    g.choose(
      C,
      cardName(p),
      [msg('Draw'), msg('Gain {0}₡', 1), msg('Decline')].map((label, value) => ({ value, ...labeled(label) })),
      p,
    ),
  function* ({ g, p }, n) {
    if (!n) return yield* g.draw(C, 1)
    if (n === 1) g.gain(C, 1, p)
  },
)
const construction = ask(
  { card: 'new_construction', choose: 'install-root' },
  ({ g, p }: CardContext) =>
    g.pick(
      C,
      msg('New remote'),
      g.corp.hand.filter(t => ['asset', 'upgrade', 'agenda'].includes(t.card.type) &&
        (g.cardPoolVersion < 7 || g.canInstall(t) && g.installServers(t).some(s => s.id === 'new'))),
      true,
      p,
    ),
  function* ({ g, p }, t) {
    if (!t) return
    // CR 8.5.13d: a card that cannot be rezzed must be revealed.
    if (p.counters.advancement >= 5 && (g.cardPoolVersion >= 7 || t.card.type !== 'agenda'))
      return yield* g.installAndRez(t, Infinity, 'agenda', 'new')
    return yield* g.install(t, 'new')
  },
)
const vote = ask(
  { card: 'voting_machine_initiative', choose: 'spend-counter' },
  ({ g, p }: CardContext) => g.yes(C, { prompt: cardName(p), yes: msg('Spend 1 agenda counter') }, p),
  function* ({ g, p }, ok) {
    if (ok) {
      addCounters(g, p, 'agenda', -1)
      if (g.cardPoolVersion >= 6) spentAgenda(g)
      if (g.runner.clicks) g.changeClicks(R, -1, p)
    }
  },
)
const puppet = ask(
  { card: 'puppet_master', choose: 'advance-target' },
  ({ g, p }: CardContext) => g.pick(C, msg('Place {0}', 1), g.installed(C).filter(canAdvance), true, p),
  function* ({ g, p }, t) {
    if (t) g.placeAdvancement(t, 1, p)
  },
)
const ice = (g: Game) => g.servers.flatMap(s => s.ice)
const sub = namedSub(['project_kusanagi', 'net'], {
  ...labeled(msg('Do 1 net damage')),
  effect: net(1),
  native: false,
  origin: 'run',
})
const augment = ask(
  { card: 'project_kusanagi', choose: 'gain-subroutine' },
  ({ g, p }: CardContext) => g.pick(C, msg('Ice'), ice(g), false, p),
  function* ({ g }, t) {
    if (t?.rezzed) grantSub(g, t, sub)
  },
)
const bioroids = (g: Game) => g.installed(C).filter(t => !t.rezzed && g.subtype(t, 'bioroid'))
function sensorTarget(g: Game, p: Piece) {
  return g.installed(C).find(t => t.rezzed && (p.marks.untilEndOfTurn
    ? p.marks['bioroid:' + t.uid]
    : t.marks['sensor:' + p.uid] === g.serial))
}
const activate = ask(
  { card: 'sensor_net_activation', choose: 'rez-bioroid' },
  ({ g, p }: CardContext) => g.pick(C, msg('Rez'), bioroids(g), false, p),
  function* ({ g, p }, t) {
    if (t) {
      if (g.cardPoolVersion >= 7) g.delayForTurn(p.snapshot({ marks: { ['bioroid:' + t.uid]: 1 } }))
      else t.marks['sensor:' + p.uid] = g.serial
      return yield* g.rezFreeGroup([t])
    }
  },
)
const protein: Effect = function* (g, p) {
  g.gain(R, 4, p)
}
const randomGrip: Effect = function* (g) {
  const cards = g.runner.hand
  if (cards.length) return yield* g.trashMany([cards[g.random(cards.length)]], R)
}

export const mumbadAgendas: Record<string, Definition> = {
  sync_everything_everywhere: {
    ...identityAbility(
      'sync_everything_everywhere',
      { caption: 'Flip identity', clickCost: 1, bothFaces: true },
      { effect: msg('Flip identity') },
      function* (g, p) {
        p.marks.face = +!p.marks.face
        g.logBoard({ kind: 'flip', uid: p.uid }, L.event(L.msg('Identity'), L.card(p)))
      },
    ),
    mod: { removeTagCredits: (_g, p) => +!p.marks.face, resourceTrashDiscount: (_g, p) => (p.marks.face ? 2 : 0) },
  },
  advanced_concept_hopper: {
    when: { runStart: g => g.flags.runs === 1 },
    on: { runStart: (g, p) => hopper({ g, p }) },
  },
  remote_data_farm: { mod: { handSize: () => 2 } },
  new_construction: {
    faceup: true,
    when: { advance: (_g, p, t) => p === t },
    on: { advance: (g, p) => construction({ g, p }) },
  },
  corporate_sales_team: {
    score: function* (g, p) {
      g.store(p, 10)
    },
    when: { turnStart: (_g, p) => !!p.counters.credit },
    on: {
      turnStart: (g, p) => hostedCredits(g, p, { kind: 'reserve', amount: 1 }),
    },
  },
  voting_machine_initiative: {
    score: function* (g, p) {
      addCounters(g, p, 'agenda', 3)
    },
    when: { turnStart: (g, p) => g.active === R && !!p.counters.agenda },
    on: { turnStart: (g, p) => vote({ g, p }) },
  },
  personality_profiles: {
    tracksHeapInstall: true,
    when: { install: (_g, _p, t) => !!t?.marks.heapInstall },
    on: { install: randomGrip, searchedStack: randomGrip },
  },
  dedicated_neural_net: {
    when: { success: g => g.run?.server === 'hq' && g.flags['success:hq'] === 1 },
    on: { success: psi('dedicated_neural_net') },
    psi: {
      match: msg('Access'),
      differ: msg('Corp chooses the HQ cards'),
      resolve: psiEffect('selectHQ'),
    },
  },
  puppet_master: { on: { success: (g, p) => puppet({ g, p }) } },
  improved_protein_source: { score: protein, steal: protein },
  merger: { stolenActive: true, mod: { points: (g, p, t) => +(t === p && g.runner.scored.includes(t)) } },
  crisis_management: {
    when: { turnStart: g => g.active === C && isTagged(g) },
    on: { turnStart: (g, p) => g.damage(1, 'meat', p) },
  },
  project_kusanagi: {
    overadvanceBenefit: true,
    score: function* (g, p) {
      addCounters(g, p, 'agenda', Math.max(0, (p.marks.advanced ?? 0) - 2))
    },
    abilities: paid(
      { effect: msg('Do 1 net damage') },
      msg('Subroutines'),
      (g, p) => augment({ g, p }),
      needRun,
    ),
  },
  show_of_force: { score: (g, p) => g.damage(2, 'meat', p) },
  sensor_net_activation: {
    score: function* (g, p) {
      addCounters(g, p, 'agenda', 1)
    },
    abilities: paid(
      { effect: msg('Rez') },
      msg('Rez'),
      (g, p) => activate({ g, p }),
      agendaTarget(g => bioroids(g).length > 0, msg('No eligible cards')),
    ),
    when: { turnEnd: (g, p) => g.cardPoolVersion < 7 || !!p.marks.untilEndOfTurn },
    orderText: {
      delayedTurnEnd: (g, p) => {
        const t = sensorTarget(g, p)
        return t ? joinMessages([msg('Derez'), cardName(t), g.hiddenMessage(t)]) : msg('No effect if resolved now.')
      },
    },
    on: {
      turnEnd: function* (g, p) {
        const t = sensorTarget(g, p)
        if (t) return yield* derez(g, t, p)
      },
    },
  },
}
