import { def } from '../../pieces.ts'
import { activated, needCounter } from '../../activated.ts'
import { termsOffer } from '../../actionTerms.ts'
import { forfeit } from '../../agenda.ts'
import {
  duringRun,
  registry,
  type CardContext,
  type Definition,
  type Effect,
  type Flow,
  type Game,
  type Piece,
} from '../../api.ts'
import { ask, cardRule, publish } from '../../effects.ts'
import { optionalQuestion } from '../../publicQuestion.ts'
import { abilityCost } from '../shared/abilityRules.ts'
import { risk } from '../../encounterData.ts'
import { refreshSubs } from '../../encounterSubs.ts'
import * as L from '../../logMessages.ts'
import { cardName, joinMessages, labeled, msg } from '../../messages.ts'
import { ruleIndex } from '../../ruleIndex.ts'
import { redirectRun } from '../../run.ts'
import { addCounters } from '../shared/counters.ts'
import { actionChange, defineRDOrder, psi } from '../shared/events.ts'
import { drawAmounts } from '../shared/amountSuggestions.ts'
import { derez } from '../shared/extras.ts'
import { click as spendClick } from '../shared/gateway.ts'
import {
  adv,
  alternatives,
  arrow,
  breaker,
  core,
  customBreak,
  defenses,
  eligible,
  end,
  eSubs,
  firstFullBreak,
  mayDraw,
  net,
  payEnd,
  tag,
  trash,
  trashProgram,
  trashResource,
  swapIce,
  iceSubtypes,
} from '../shared/ice.ts'
import { selectCards } from '../shared/selection.ts'
import { traced } from './traced.ts'

const bloomSites = (g: Game, p: Piece, t: Piece) => g.installServers(t).filter(s => s.id !== p.server)
const bloomServer = ask(
  { card: 'bloom', choose: 'server' },
  ({ g, p, t }: CardContext & { t: Piece }) =>
    g.choose(
      'corp',
      msg('Choose a server'),
      bloomSites(g, p, t).map(s => ({
        value: s.id,
        ...labeled(s.id === 'new' ? msg('New remote') : L.server(s)),
      })),
      p,
    ),
  function* ({ g, p, t }, i): Flow {
    yield* g.install(t, bloomSites(g, p, t)[i].id, Infinity)
  },
)
const bloomIce = ask(
  { card: 'bloom', choose: 'install-ice' },
  ({ g, p, inside }: CardContext & { inside: boolean }) =>
    g.pick(
      'corp',
      inside ? msg('Install ice inward from {0} for free?', cardName(p)) : msg('Choose ice'),
      g.corp.hand.filter(q => q.card.type === 'ice' && g.canInstall(q, Infinity) && (inside || bloomSites(g, p, q).length)),
      true,
      p,
      { installDiscount: Infinity, ...(inside ? { inwardFrom: p.uid, server: p.server } : {}) },
    ),
  function* ({ g, p, inside }, t): Flow {
    if (!t) return
    if (!inside) return yield* bloomServer({ g, p, t })
    const site = g.servers.find(s => s.ice.includes(p))
    if (site) yield* g.install(t, site.id, Infinity, site.ice.indexOf(p))
  },
)
const bloom = (inside: boolean) =>
  arrow(
    risk({ installFrom: 'hq', iceOnly: inside ? 'inward' : 'outer' }, (g, p) => bloomIce({ g, p, inside })),
    child => child.choice === 'install-ice' || child.choice === 'server' || child.install,
  )
const copy = ask(
  { card: 'loki', choose: 'copy-ice' },
  ({ g, p }: CardContext) =>
    g.pick(
      'corp',
      msg('Choose ice'),
      defenses(g).filter(t => t !== p && t.rezzed),
      false,
      p,
    ),
  function* ({ g, p }, q): Flow {
    const r = g.run!
    if (!q) return
    const rows = g.subs(q).map(s => ruleIndex().copies.get(s)!)
    for (const type of iceSubtypes(g, q)) r.flags['runType:' + type + ':' + p.uid] = 1
    ;((r.gainedSubs ??= {})['before:' + p.uid] ??= []).unshift(...rows)
    if (r.beforeSubs?.length) r.boosts.copiedAfterPrefix = rows.length
    refreshSubs(g)
  },
)
const empty = ask(
  { card: 'loki', choose: 'shuffle-grip' },
  ({ g, p }: CardContext) => g.yes('runner', joinMessages([msg('Shuffle'), msg('Grip'), msg('Stack')]), p),
  function* ({ g }, yes): Flow {
    if (!yes) return g.endRun()
    for (const t of g.runner.hand.slice()) g.move(t, 'deck')
    g.shuffle('runner')
  },
)
const returnHQ = ask(
  { card: 'miraju', choose: 'shuffle-hq' },
  ({ g, p }: CardContext) => g.pick('corp', msg('Shuffle into R&D'), g.corp.hand, false, p),
  function* ({ g }, t): Flow {
    if (t) g.move(t, 'deck')
    g.shuffle('corp')
  },
)
const miraju = cardRule(
  'miraju',
  function* (data: CardContext & { leave?: true }): Flow {
    if (!data.leave) return yield* returnHQ(data)
    if (data.p.rezzed) yield* derez(data.g, data.p)
  },
  child => child.draw || child.choice === 'draw' || child.mechanic === 'run-interrupt',
)
const leave = ask(
  { card: 'miraju', choose: 'jack-out' },
  ({ g, p }: CardContext) => g.yes('runner', msg('Jack out'), p, 'jackOut'),
  function* ({ g, p }, yes): Flow {
    if (yes) yield* miraju.resolve({ g, p, leave: true }, g.jackOut())
    else if (p.rezzed) yield* derez(g, p)
  },
)
const storm = ask(
  { card: 'sand_storm', choose: 'new-server' },
  ({ g, p }: CardContext) =>
    g.choose(
      'corp',
      msg('Choose a server'),
      g.servers.filter(s => s.id !== p.server).map(s => ({ value: s.id, ...labeled(L.server(s)) })),
      p,
    ),
  function* ({ g, p }, i): Flow {
    const site = g.servers.find(s => s.ice.includes(p)),
      to = g.servers.filter(s => s.id !== p.server)[i]
    if (!site) return
    site.ice.splice(site.ice.indexOf(p), 1)
    p.server = to.id
    to.ice.push(p)
    const r = g.run
    if (r?.ice === p && !r.flags.forcedDepth) {
      r.server = to.id
      r.position = to.ice.length
      r.flags.followsIce = 1
    }
    g.logBoard(
      { kind: 'move', uid: p.uid },
      L.line('corp', 'ice', L.text('{card} moves to {server}', { card: L.card(p), server: L.server(to) })),
    )
    yield* g.trash(p)
  },
)
export function swapRoots(g: Game, t: Piece, q: Piece) {
  const a = g.servers.find(s => s.root.includes(t))!,
    b = g.servers.find(s => s.root.includes(q))!
  const i = a.root.indexOf(t),
    j = b.root.indexOf(q)
  a.root[i] = q
  b.root[j] = t
  t.server = b.id
  q.server = a.id
  g.logBoard(
    [t, q].map(x => ({ kind: 'move', uid: x.uid })),
    L.line('corp', 'ice', msg('Swap'), L.server(a), L.server(b)),
  )
}
export function fits(g: Game, t: Piece, out: Piece) {
  const site = g.servers.find(s => s.root.includes(out))!
  if (!g.installServers(t).some(s => s.id === site.id)) return false
  if (
    t.card.type !== 'upgrade' &&
    (!site.id.startsWith('remote') || site.root.some(q => q !== out && q !== t && q.card.type !== 'upgrade'))
  )
    return false
  return !g.subtype(t, 'region') || !site.root.some(q => q !== out && q !== t && g.subtype(q, 'region'))
}
const swapTargets = (g: Game, p: Piece) => g.servers.flatMap(s => [...s.root, ...s.ice]).filter(t => t !== p)
const partners = (g: Game, p: Piece, t: Piece) =>
  swapTargets(g, p).filter(
    q =>
      q !== t &&
      (t.card.type === 'ice' ? q.card.type === 'ice' : q.card.type !== 'ice' && fits(g, t, q) && fits(g, q, t)),
  )
const swapOther = ask(
  { card: 'metamorph', choose: 'swap-other' },
  ({ g, p, t }: CardContext & { t: Piece }) => g.pick('corp', msg('Swap'), partners(g, p, t), false, t),
  function* ({ g, t }, q): Flow {
    if (!q) return
    if (q.card.type === 'ice') {
      swapIce(g, t, q, 'corp')
      return
    }
    swapRoots(g, t, q)
  },
)
const swap = ask(
  { card: 'metamorph', choose: 'swap' },
  ({ g, p }: CardContext) =>
    g.pick(
      'corp',
      msg('Swap'),
      swapTargets(g, p).filter(q => partners(g, p, q).length > 0),
      false,
      p,
    ),
  function* (data, t): Flow {
    if (t) yield* swapOther({ ...data, t })
  },
)
const tithonium = cardRule(
  'tithonium',
  function* (data: CardContext & { agenda?: Piece; cost?: number }): Flow<number> {
    if (data.agenda)
      publish({
        kind: 'rez-quote',
        cost: 0,
        discount: { payment: { kind: 'forfeit', card: data.agenda }, amount: data.cost! },
      })
    else data.g.endRun()
    return 0
  },
  child => child.event === 'forfeit' || child.trash || child.choice === 'trash-runner-card',
)
const tithonPay = ask(
  { card: 'tithonium', choose: 'forfeit' },
  ({ g, p, cost }: CardContext & { cost: number }) =>
    g.pick(
      'corp',
      msg('Forfeit an agenda'),
      g.corp.scored.filter(t => !t.marks.noForfeit),
      g.money('corp', 'rez', p) >= cost,
      p,
      { purpose: 'forfeit', verb: 'Forfeit' },
    ),
  function* (data, agenda): Flow<number> {
    if (!agenda) {
      publish({ kind: 'rez-quote', cost: data.cost })
      return data.cost
    }
    return yield* tithonium.resolve({ ...data, agenda }, forfeit(data.g, agenda))
  },
)
export const iceKitara: Record<string, Definition> = {
  bloom: { subs: [bloom(false), bloom(true)] },
  loki: {
    encounter: (g, p) => copy({ g, p }),
    subs: [
      arrow(
        risk({ end: 'conditional' }, function* (g, p) {
          if (!g.runner.hand.length && g.runner.deck.length < 2) g.endRun()
          else yield* empty({ g, p })
        }),
        child => child.choice === 'shuffle-grip',
      ),
    ],
  },
  miraju: {
    when: { encounterEnd: (g, p, t) => t === p && g.run!.subs.some(s => s.native && s.broken) },
    on: {
      encounterEnd: function* (g, p) {
        if (duringRun(g)) {
          redirectRun(g, 'archives', 'outside')
          if (!g.run!.flags.noJackOut) return yield* leave({ g, p })
        }
        if (p.rezzed) yield* derez(g, p)
      },
    },
    subs: [
      arrow(
        (g, p) => miraju.resolve({ g, p }, mayDraw()(g, p)),
        child => !!child.card || child.choice === 'shuffle-hq',
      ),
    ],
  },
  metamorph: {
    subs: [
      arrow(
        (g, p) => swap({ g, p }),
        child => child.choice === 'swap' || child.choice === 'swap-other',
      ),
    ],
  },
  sand_storm: {
    subs: [
      arrow(
        risk({ selfTrash: true }, function* (g, p) {
          if (p.zone === 'installed') yield* storm({ g, p })
        }),
        child => child.choice === 'new-server' || child.trash,
      ),
    ],
  },
  tithonium: {
    ai: { forfeitRezDiscount: 'full' },
    replacesRezCost: true,
    noHost: true,
    rez: function* (g, p) {
      yield* g.trashMany(g.hosted(p), 'game')
    },
    rezDiscount: g => (g.corp.scored.some(t => !t.marks.noForfeit) ? Infinity : 0),
    payRez: (g, p, cost) => tithonPay({ g, p, cost }),
    subs: [
      trashProgram,
      trashProgram,
      arrow(
        risk({ trash: true, end: 'run' }, function* (g, p) {
          yield* tithonium.resolve({ g, p }, trashResource(g, p))
        }),
        child => !!child.card,
      ),
    ],
  },
}
const destroy = function* ({ g, p }: CardContext): Flow {
  if (p.zone === 'installed') yield* g.trash(p)
}
const mganga = cardRule('mganga', destroy, child => child.damage)
const aimor = cardRule('aimor', destroy, child => child.trash)
const juaBack = ask(
  { card: 'jua', choose: 'return-card' },
  ({ g, p, cards }: CardContext & { cards: Piece[] }) =>
    g.pick('runner', msg('Return a card to the top of your stack'), cards, false, p),
  function* ({ g }, q): Flow {
    if (q) yield* g.uninstall(q, 'deck')
  },
)
const jua = selectCards(
  'jua',
  ({ g, p }: CardContext) => ({
    focus: p,
    count: 2,
    side: 'corp',
    prompt: msg('Choose a card'),
    pieces: g.installed('runner'),
    verb: 'Choose',
  }),
  function* (data, cards): Flow {
    if (cards.length) yield* juaBack({ g: data.g, p: data.p, cards })
  },
)
const nextCount = (g: Game) => defenses(g).filter(q => q.rezzed && g.subtype(q, 'next')).length
const nextDraw = ask(
  { card: 'next_sapphire', choose: 'draw-count' },
  ({ g, p }: CardContext) => g.choose('corp', msg('Draw'), drawAmounts(g, nextCount(g)), p),
  function* ({ g }, n): Flow {
    if (n) yield* g.draw('corp', n)
  },
)
const sapphire = selectCards(
  'next_sapphire',
  ({ g, p, back }: CardContext & { back: boolean }) => ({
    focus: p,
    side: 'corp',
    pieces: back ? g.corp.hand : g.corp.discard,
    count: nextCount(g),
    optional: true,
    prompt: back ? msg('Shuffle into R&D') : msg('Add to HQ'),
    verb: back ? 'Shuffle' : 'Add to HQ',
  }),
  function* ({ g, back }, cards): Flow {
    for (const t of cards) g.move(t, back ? 'deck' : 'hand')
    if (back) g.shuffle('corp')
  },
)
const reorder = defineRDOrder('anansi', 'corp', { inPlace: true })
const again = ask(
  { card: 'anansi', choose: 'runner-draw' },
  ({ g, p }: CardContext) => g.yes('runner', joinMessages([msg('Pay {0}₡', 2), msg('Draw 1 card')]), p),
  function* (data, yes): Flow {
    if (yes) yield* anansi.resolve({ ...data, paid: true }, data.g.fund('runner', 2))
  },
)
const anansi = cardRule(
  'anansi',
  function* ({ g, p, paid }: CardContext & { paid?: true }): Flow {
    if (paid) yield* g.draw('runner', 1)
    else if (g.money('runner') >= 2) yield* again({ g, p })
  },
  child => child.choice === 'draw' || child.draw || child.paying,
)
const sadOrder = defineRDOrder('sadaka', 'corp', { inPlace: true })
const sad = cardRule(
  'sadaka',
  function* (data: CardContext & { order?: true; resource?: true }): Flow {
    if (data.order) return yield* mayDraw()(data.g, data.p)
    if (data.resource) return yield* sad.resolve({ g: data.g, p: data.p }, trashResource(data.g, data.p))
    return yield* destroy(data)
  },
  child => child.choice === 'arrange-rd' || child.trash || child.choice === 'trash-runner-card',
)
const chooseOrder = ask(
  { card: 'sadaka', choose: 'shuffle-or-order' },
  ({ g, p, top }: CardContext & { top: Piece[] }) =>
    g.choose(
      'corp',
      cardName(p),
      [
        { value: 'order', ...labeled(msg('Apply order')) },
        { value: 'shuffle', ...labeled(msg('Shuffle')) },
      ],
      p,
      'mode',
    ),
  function* ({ g, p, top }, shuffle): Flow {
    if (shuffle) {
      g.shuffle('corp')
      yield* mayDraw()(g, p)
    } else yield* sad.resolve({ g, p, order: true }, sadOrder({ g, source: p, top }))
  },
)
const sadHQ = ask(
  { card: 'sadaka', choose: 'trash-hq' },
  ({ g, p }: CardContext) => g.pick('corp', msg('Trash from HQ'), g.corp.hand, true, p, { purpose: 'trash' }),
  function* (data, t): Flow {
    if (t) yield* sad.resolve({ ...data, resource: true }, data.g.trashAsCost(t))
    else yield* destroy(data)
  },
)
const bonus = ask(
  { card: 'oduduwa', choose: 'advance-ice' },
  ({ g, p }: CardContext) =>
    g.pick(
      'corp',
      msg('Place {0} advancement counters', adv(p, g)),
      defenses(g).filter(q => q !== p),
      true,
      p,
      { purpose: 'advance' },
    ),
  function* ({ g, p }, q): Flow {
    if (q) g.placeAdvancement(q, adv(p, g), p)
  },
)
const kamali = ask(
  { card: 'kamali_1_0', choose: 'trash-or-core' },
  ({ g, p, type }: CardContext & { type: string }) =>
    g.pick('runner', msg('Trash an installed Runner card'), eligible(g, type), true, p, {
      purpose: 'trash',
      declineLabel: 'Suffer 1 core damage',
    }),
  function* ({ g, p }, q): Flow {
    if (q) yield* g.trashAsCost(q)
    else yield* g.damage(1, 'core', p)
  },
)
const mlinzi = ask(
  { card: 'mlinzi', choose: 'mill-or-damage' },
  ({ g, p, n }: CardContext & { n: number }) =>
    g.choose(
      'runner',
      cardName(p),
      [
        { value: 'mill', ...labeled(joinMessages([msg('Trash'), msg('Top of stack'), msg('{0} cards', n + 1)])) },
        { value: 'damage', ...labeled(msg('Deal {0} net damage', n)), subEffect: { damage: n } },
      ],
      p,
      'mode',
    ),
  function* ({ g, p, n }, hurt): Flow {
    if (hurt) yield* g.damage(n, 'net', p)
    else yield* g.trashMany(g.runner.deck.slice(0, n + 1), 'runner')
  },
)
const night: Effect = function* (g, p) {
  if (g.runner.clicks > 0) g.changeClicks('runner', -1, p)
  actionChange(g, p, 1)
}
const survey = (g: Game, p: Piece) => 2 * (g.servers.find(s => s.id === p.server)?.ice.length || 0)
iceKitara.najja_1_0 = { iceBreakCost: -1, subs: [end, end] }
iceKitara.mganga = {
  psi: {
    match: msg('Do 1 net damage'),
    differ: msg('Deal {0} net damage', 2),
    resolve: function* ({ g, p }, different): Flow {
      yield* mganga.resolve({ g, p }, g.damage(different ? 2 : 1, 'net', p))
    },
  },
  subs: [
    arrow(
      risk({ damage: 2, selfTrash: true }, psi('mganga')),
      child => child.mechanic === 'psi' || child.choice === 'bid' || !!child.card || child.trash,
    ),
  ],
}
iceKitara.nightdancer = { subs: [night, night] }
iceKitara.aimor = {
  subs: [
    arrow(
      risk({ selfTrash: true }, (g, p) => aimor.resolve({ g, p }, g.trashMany(g.runner.deck.slice(0, 3), 'corp'))),
      child => !!child.card || child.trash,
    ),
  ],
}
iceKitara.jua = {
  encounter: function* (g) {
    g.flags.noRunnerInstall = 1
  },
  subs: [
    arrow(
      function* (g, p) {
        if (g.installed('runner').length >= 2) return yield* jua({ g, p })
      },
      child => child.choice === 'select-cards' || child.choice === 'return-card' || child.mechanic === 'uninstall',
    ),
  ],
}
iceKitara.next_sapphire = {
  subs: [
    arrow(
      (g, p) => nextDraw({ g, p }),
      child => child.choice === 'draw-count' || child.draw,
    ),
    arrow(
      (g, p) => sapphire({ g, p, back: false }),
      child => child.choice === 'select-cards',
    ),
    arrow(
      (g, p) => sapphire({ g, p, back: true }),
      child => child.choice === 'select-cards',
    ),
  ],
}
iceKitara.anansi = {
  when: { encounterEnd: (g, p, t) => t === p && !g.run!.boosts.fullyBroken },
  on: { encounterEnd: net(3) },
  subs: [
    arrow(
      function* (g, p) {
        const top = g.corp.deck.slice(0, 5)
        g.lookAtTop('corp', top, { publicCount: true })
        yield* reorder({ g, top, source: p })
      },
      child => child.choice === 'arrange-rd',
    ),
    arrow(
      (g, p) => anansi.resolve({ g, p }, mayDraw()(g, p)),
      child => !!child.card || child.choice === 'runner-draw' || child.draw,
    ),
    net(1),
  ],
}
iceKitara.sadaka = {
  subs: [
    arrow(
      function* (g, p) {
        const top = g.corp.deck.slice(0, 3)
        g.lookAtTop('corp', top, { publicCount: true })
        yield* chooseOrder({ g, p, top })
      },
      child => !!child.card || child.choice === 'shuffle-or-order' || child.choice === 'draw' || child.draw,
    ),
    arrow(
      risk({ trash: true, selfTrash: true }, (g, p) => sadHQ({ g, p })),
      child => !!child.card || child.choice === 'trash-hq' || child.trash,
    ),
  ],
}
const eula = payEnd('endless_eula', 1, 1)
iceKitara.endless_eula = { subs: [eula, eula, eula, eula, eula, eula] }
iceKitara.oduduwa = {
  encounter: function* (g, p) {
    g.placeAdvancement(p, 1, p)
    yield* bonus({ g, p })
  },
  subs: [end, end],
}
iceKitara.kamali_1_0 = {
  iceBreakCost: -1,
  subs: ['resource', 'hardware', 'program'].map(type =>
    arrow(
      risk({ damage: 1, core: true, trash: true }, (g, p) => kamali({ g, p, type })),
      child => child.choice === 'trash-or-core' || child.damage || child.trash,
    ),
  ),
}
iceKitara.masvingo = {
  advanceable: true,
  rez: function* (g, p) {
    g.placeAdvancement(p, 1, p)
  },
  previewSubs: [end],
  printedSubs: () => [],
  subs: (g, p) => eSubs(adv(p, g)),
}
iceKitara.next_diamond = { ai: { discountPerIce: { subtype: 'next' } }, cost: g => -nextCount(g), subs: [core(), core(), trash] }
iceKitara.mlinzi = {
  subs: [1, 2, 3].map(n =>
    arrow(
      risk({ damage: n }, function* (g, p) {
        if (g.runner.deck.length < n + 1) yield* g.damage(n, 'net', p)
        else yield* mlinzi({ g, p, n })
      }),
      child => child.choice === 'mill-or-damage' || child.damage || child.trash,
    ),
  ),
}
iceKitara.surveyor = {
  strength: survey,
  ...traced(
    'surveyor',
    { base: survey, consequenceMessage: msg('Give the Runner 2 tags.'), success: tag(2) },
    { base: survey, consequenceMessage: msg('End the run'), success: end },
  ),
}

const puffer = ask(
  { card: 'puffer', choose: 'power' },
  ({ g, p }: CardContext) =>
    g.choose(
      'runner',
      msg('Power counters'),
      [
        { value: 'add', ...labeled(msg('+1 power')) },
        ...(p.counters.power ? [{ value: 'remove', ...labeled(msg('Spend 1 power counter')) }] : []),
      ],
      p,
      'mode',
    ),
  function* ({ g, p }, remove): Flow {
    addCounters(g, p, 'power', remove ? -1 : 1)
    if (p.host) {
      const current = { ...p.card, memory: (p.card.memory || 0) + (p.counters.power || 0) }
      if (def(p.host).hosts?.accepts?.(current, p.host.card) === false) yield* g.trash(p)
    }
  },
)
const painted = function* ({ g, p, type }: CardContext & { type: 'barrier' | 'code gate' }): Flow {
  const t = g.run!.ice!
  p.marks.painted = g.serial
  g.run!.boosts['type:' + type + ':' + t.uid] = 1
  g.logBoard(
    { kind: 'subtype', uid: t.uid },
    L.line(
      'corp',
      'ice',
      L.text('{card} gains {types} this encounter', { card: L.card(t), types: L.msg(type) }),
      L.card(p),
    ),
  )
}
const paintCost = abilityCost(2)
const laamb = cardRule('laamb', painted, (child, { p }) => child.pays('runner', p, paintCost.amount, 'ability'))
const engolo = cardRule('engolo', painted, (child, { p }) => child.pays('runner', p, paintCost.amount, 'ability'))
const paint = optionalQuestion<CardContext & { type: 'barrier' | 'code gate' }>({ mechanic: 'ice', choose: 'buy-subtype' }, {
  data: (g, p) => ({ g, p, type: registry[p.id].breaker!.type === 'barrier' ? 'barrier' : 'code gate' }),
  ready: d => d.p.marks.painted !== d.g.serial && paintCost.ready(d),
  offer: ({ g, p, type }) => g.yes('runner', joinMessages([paintCost.cost, msg(type)]), p),
  resolve: function* (data, yes) {
    if (yes) yield* (data.type === 'barrier' ? laamb : engolo).resolve(data, paintCost.pay(data))
  },
})
function painter(base: Definition): Definition {
  return {
    ...base,
    declineRest: { timing: 'encounter', since: 6 },
    when: { encounter: (g, p) => p.marks.painted !== g.serial },
    on: { encounter: paint },
  }
}
const grow = ask(
  { mechanic: 'ice', choose: 'gain-virus-counter' },
  ({ g, p }: CardContext) => g.yes('runner', msg('Place 1 virus counter here.'), p),
  function* ({ g, p }, yes): Flow {
    if (yes) addCounters(g, p, 'virus')
  },
)
const counters = (g: Game) => g.installed('runner').filter(q => q.counters.virus)
const payVirus = ask(
  { mechanic: 'ice', choose: 'spend-virus-counter' },
  ({ g, p }: CardContext & { breaking: boolean }) =>
    g.pick('runner', msg('Spend virus counter'), counters(g), false, p),
  function* ({ g, p, breaking }, q): Flow {
    if (!q) return
    if (breaking) g.spendBreakCounter(q, 'virus')
    else {
      addCounters(g, q, 'virus', -1, p)
      g.boost(p, 1)
    }
  },
)
const available = (g: Game, p: Piece) => (counters(g).length ? undefined : needCounter(p, 'virus'))
const pump = termsOffer({ effect: msg('+{0} strength', 1), cost: L.counter(1, 'virus') })
const buyStrength = activated({ terms: pump.terms, kind: 'pump', need: available }, (g, p) => [
  { kind: 'ability', ...pump, exec: () => payVirus({ g, p, breaking: false }) },
])
function hivemindBreaker(type: string): Definition {
  return {
    ai: { virus: { onSuccess: 'any', sharedBreak: true } },
    on: { success: (g, p) => grow({ g, p }) },
    abilities: alternatives(
      customBreak(type, 1, available, L.counter(1, 'virus'), (g, p) => payVirus({ g, p, breaking: true })),
      buyStrength,
    ),
  }
}
export const breakersKitara: Record<string, Definition> = {
  yusuf: hivemindBreaker('barrier'),
  musaazi: hivemindBreaker('sentry'),
  puffer: {
    ...breaker('sentry', 1, 1, 2, 1),
    extraMemory: p => p.counters.power || 0,
    strength: (_g, p) => p.counters.power || 0,
    abilities: spendClick({ effect: msg('Power counters') }, msg('Counter'), (g, p) => puffer({ g, p })),
  },
  laamb: painter(breaker('barrier', 2, 999, 3, 6)),
  engolo: painter(breaker('code gate', 1, 1, 2, 4)),
  amina: {
    ...breaker('code gate', 2, 3, 2, 3),
    ...firstFullBreak('Refund', function* (g) {
      if (g.corp.credits) g.gain('corp', -1)
    }),
  },
}
