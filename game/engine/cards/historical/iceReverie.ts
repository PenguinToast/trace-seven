import { blockedBreaks } from '../../breakers.ts'
import { activated } from '../../activated.ts'
import { termsOffer } from '../../actionTerms.ts'
import {
  duringRun, grantAbility,
  type CardContext,
  type Definition,
  type Effect,
  type Flow,
  type Game,
  type OfferAbility,
  type Option,
  type Piece,
} from '../../api.ts'
import { printedBreak, printedPump } from '../../breakRequirements.ts'
import { ask, cardRule } from '../../effects.ts'
import { risk } from '../../encounterData.ts'
import { namedSub, refreshSubs } from '../../encounterSubs.ts'
import { canHostOnIce } from '../../installPlan.ts'
import * as L from '../../logMessages.ts'
import type { Match } from '../../match.ts'
import { cardName, joinMessages, labeled, msg } from '../../messages.ts'
import { def } from '../../pieces.ts'
import { needPayment, isTagged, preventsDamageCost } from '../../requirements.ts'
import { canRez, rezFee } from '../../rez.ts'
import { amounts } from '../shared/events.ts'
import { drawAmounts } from '../shared/amountSuggestions.ts'
import { arrow, breaker, customBreak, defenses, end, gain, gainThen, loss, net, swapIce, when } from '../shared/ice.ts'
import { cardTypeOptions, chooseCardType } from '../shared/typeChoices.ts'
import { selectCards } from '../shared/selection.ts'

const meridian = ask(
  { card: 'meridian', choose: 'negative-agenda' },
  ({ g, p }: CardContext) =>
    g.choose(
      'runner',
      cardName(p),
      [
        { value: 'score', ...labeled(msg('Add to your score area for −1 agenda point')) },
        {
          value: 'end',
          ...labeled(joinMessages([(g.cardPoolVersion ?? 4) >= 6 ? L.gain('corp', 4) : msg('Gain {0}₡', 4), msg('End the run')])),
          subEffect: { end: 'run' },
        },
      ],
      p,
      'mode',
    ),
  function* ({ g, p }, stop): Flow {
    if (stop) {
      g.gain('corp', 4)
      g.endRun()
    } else g.addToScore(p, 'runner', -1)
  },
)
const agendas = selectCards(
  'gatekeeper',
  ({ g, p }: CardContext) => ({
    count: 3,
    focus: p,
    side: 'corp',
    optional: true,
    verb: 'Shuffle',
    prompt: msg('Shuffle into R&D'),
    pieces: g.corp.hand.concat(g.corp.discard).filter(q => q.card.type === 'agenda'),
  }),
  function* ({ g, p }, cards): Flow {
    if (cards.length) {
      g.revealCards('corp', cards, { by: p })
      for (const q of cards) g.move(q, 'deck')
    }
    g.shuffle('corp')
  },
)
const returnThree = cardRule(
  'gatekeeper',
  function* (data: CardContext): Flow {
    yield* agendas(data)
  },
  child => child.draw,
)
const drawThree = ask(
  { card: 'gatekeeper', choose: 'draw-count' },
  ({ g, p }: CardContext) => g.choose('corp', msg('Draw'), drawAmounts(g, 3), p),
  function* (data, n): Flow {
    if (n) yield* returnThree.resolve(data, data.g.draw('corp', n))
    else yield* agendas(data)
  },
)
const decline = ask(
  { card: 'otoroshi', choose: 'pay-or-access' },
  ({ g, p }: CardContext & { q: Piece }) =>
    g.choose(
      'runner',
      cardName(p),
      [
        { value: 'pay', ...labeled(msg('Pay {0}₡', 3)), creditCost: 3 },
        { value: 'access', ...labeled(msg('Access')) },
      ],
      p,
      'mode',
    ),
  function* ({ g, q }, access): Flow {
    if (access) yield* g.access(q)
    else yield* g.fund('runner', 3)
  },
)
const advanceN = ask(
  { card: 'otoroshi', choose: 'advancements' },
  ({ g, q }: CardContext & { q: Piece }) => g.choose('corp', msg('Advancement counters'), amounts(3), q),
  function* (data, n): Flow {
    const { g, p, q } = data
    if (n) g.placeAdvancement(q, n, p)
    if (g.money('runner') >= 3) yield* decline(data)
    else yield* g.access(q)
  },
)
const force = ask(
  { card: 'otoroshi', choose: 'root-card' },
  ({ g, p }: CardContext) =>
    g.pick(
      'corp',
      msg('Place {0} advancement counters', '0–3'),
      g.servers.filter(s => s.id.startsWith('remote')).flatMap(s => s.root),
      true,
      p,
      { purpose: 'advance' },
    ),
  function* (data, q): Flow {
    if (q) yield* advanceN({ ...data, q })
  },
)
const swap = ask(
  { card: 'thimblerig', choose: 'swap-ice' },
  ({ g, p }: CardContext) =>
    g.pick(
      'corp',
      msg('Swap'),
      defenses(g).filter(t => t !== p),
      true,
      p,
    ),
  function* ({ g, p }, q): Flow {
    if (q) swapIce(g, p, q, 'corp')
  },
)
const swapOffer: Effect = (g, p) => swap({ g, p })
const tagged = (s: Effect) =>
  arrow(
    risk({ ...s.subEffect, tag: true }, function* (g, p) {
      if (isTagged(g)) yield* s(g, p)
      else yield* g.tag(1, false, p)
    }),
    child => child.tag || child.damage,
  )
const gate = ask(
  { card: 'peeping_tom', choose: 'tag-or-end' },
  ({ g, p }: CardContext) => g.yes('runner', msg('Take 1 tag'), p),
  function* ({ g, p }, yes): Flow {
    if (yes) yield* g.tag(1, true, p)
    else g.endRun()
  },
)
const peek = namedSub(['peeping_tom', 'type'], {
  native: false,
  ...labeled(msg('End the run unless the Runner takes 1 tag.')),
  effect: arrow(
    risk({ end: 'conditional', tag: true }, function* (g, p) {
      if (g.mod('preventTagCost')) g.endRun()
      else yield* gate({ g, p })
    }),
    child => child.choice === 'tag-or-end' || child.tag,
  ),
})
const types = ['event', 'program', 'hardware', 'resource'] as const
const tomOptions = (g: Game) => (g.cardPoolVersion ?? 4) < 6
  ? types.map(type => ({ value: type, ...labeled(msg(type)) })) : cardTypeOptions
const tom = ask(
  { card: 'peeping_tom', choose: 'runner-type' },
  ({ g, p }: CardContext) =>
    g.choose(
      'corp',
      (g.cardPoolVersion ?? 4) < 6 ? cardName(p) : chooseCardType,
      tomOptions(g),
      p,
      'mode',
    ),
  function* ({ g, p }, i): Flow {
    const type = tomOptions(g)[i]
    if ((g.cardPoolVersion ?? 4) >= 6) g.log(L.corp(L.msg('Corp chooses {0}', type.labelMessage), L.card(p)))
    g.revealCards('runner', g.runner.hand, { by: p })
    const n = g.runner.hand.filter(q => q.card.type === type.value).length
    ;((g.run!.gainedSubs ??= {})[p.uid] ??= []).push(...Array(n).fill(peek))
    refreshSubs(g)
  },
)
const transfer = gainThen(1, loss(1))
const money = namedSub(['blockchain', 'credit'], {
  ...labeled(msg('Gain 1[credit] and the Runner loses 1[credit].')),
  effect: transfer,
})
const bonus = namedSub(['blockchain', 'transaction'], { ...money, native: false, origin: 'before' })
const finish = namedSub(['blockchain', 'end-run'], { ...labeled(msg('End the run.')), effect: end })
const move = cardRule(
  'formicary',
  function* ({ g, p }: CardContext): Flow {
    const r = g.run!
    if (!p.rezzed || r.ended) return
    const from = g.servers.find(s => s.ice.includes(p))!,
      to = g.servers.find(s => s.id === r.server)!
    from.ice.splice(from.ice.indexOf(p), 1)
    to.ice.unshift(p)
    p.server = to.id
    r.position = 1
    r.flags.encounterInnermost = 1
    g.logBoard(
      { kind: 'move', uid: p.uid },
      L.line(
        'corp',
        'ice',
        L.text('{card} moves to {server}', { card: L.card(p), server: L.server(to) }),
        msg('Innermost'),
      ),
    )
  },
  child => child.rez,
)
const approach = ask(
  { card: 'formicary', choose: 'rez-to-move' },
  ({ g, p }: CardContext) =>
    g.yes('corp', joinMessages([msg('Rez {0}', cardName(p)), msg('Pay {0}₡', rezFee(g as Match, p))]), p),
  function* (data, yes): Flow {
    if (yes) yield* move.resolve(data, data.g.rez(data.p))
  },
)
const damage = ask(
  { card: 'formicary', choose: 'damage-or-end' },
  ({ g, p }: CardContext) => g.yes('runner', msg('Suffer 2 net damage'), p),
  function* ({ g, p }, yes): Flow {
    if (yes) yield* g.damage(2, 'net', p, true)
    else g.endRun()
  },
)
const triple = ask(
  { card: 'slot_machine', choose: 'advance-card' },
  ({ g, p }: CardContext) =>
    g.pick('corp', msg('Place {0} advancement counters', 3),
      (g.cardPoolVersion ?? 4) < 6 ? g.installed('corp') : [...g.installed('corp'), ...g.installed('runner')],
      false, p, { purpose: 'advance' }),
  function* ({ g, p }, q): Flow {
    if (q) g.placeAdvancement(q, 3, p)
  },
)
const border = cardRule(
  'border_control',
  function* ({ g }: CardContext): Flow {
    g.endRun()
  },
  child => child.trash,
)
const stop = termsOffer({ effect: msg('End the run'), cost: msg('Trash this card') })
export const iceReverie: Record<string, Definition> = {
  meridian: {
    subs: [
      arrow(
        risk({ end: 'conditional' }, (g, p) => meridian({ g, p })),
        child => child.choice === 'negative-agenda',
      ),
    ],
  },
  gatekeeper: {
    rez: function* (g, p) {
      p.marks.gatekeeper = g.serial
    },
    strength: (g, p) => (p.marks.gatekeeper === g.serial ? 6 : 0),
    subs: [
      arrow(
        (g, p) => drawThree({ g, p }),
        child => child.choice === 'draw-count' || child.choice === 'select-cards' || !!child.card,
      ),
      end,
    ],
  },
  otoroshi: {
    subs: [
      arrow(
        (g, p) => force({ g, p }),
        child =>
          ['root-card', 'advancements', 'pay-or-access'].includes(child.choice ?? '') ||
          child.paying ||
          child.mechanic === 'access-card',
      ),
    ],
  },
  thimblerig: {
    when: { turnStart: g => g.active === 'corp', passIce: (_g, p, t) => p === t },
    on: { turnStart: swapOffer, passIce: swapOffer },
    subs: [end],
  },
  hydra: { subs: [tagged(net(3)), tagged(gain(5)), tagged(end)] },
  peeping_tom: { previewSubs: [peek.effect], encounter: (g, p) => tom({ g, p }), subs: [] },
  blockchain: {
    previewSubs: [transfer, transfer, end],
    printedSubs: () => [money, finish],
    subs: g => [
      ...Array(
        Math.floor(
          g.corp.discard.filter(q => q.faceup && q.card.type === 'operation' && g.subtype(q, 'transaction')).length / 2,
        ),
      ).fill(bonus),
      money,
      finish,
    ],
  },
  formicary: {
    rezOnApproach: true,
    when: { approachServer: (g, p) => !p.rezzed && canRez(g as Match, p) },
    on: { approachServer: (g, p) => approach({ g, p }) },
    subs: [
      arrow(
        risk({ end: 'conditional', damage: 2 }, function* (g, p) {
          if (preventsDamageCost(g, 'net') || g.runner.hand.length < 2) g.endRun()
          else yield* damage({ g, p })
        }),
        child => child.choice === 'damage-or-end' || child.damage,
      ),
    ],
  },
  slot_machine: {
    encounter: function* (g, p) {
      const q = g.runner.deck.shift()
      if (q) g.runner.deck.push(q)
      const top = g.runner.deck.slice(0, 3)
      g.revealCards('runner', top, { by: p })
      g.run!.boosts.slot = Math.max(0, ...types.map(type => top.filter(c => c.card.type === type).length))
    },
    subs: [
      loss(3),
      when(g => (g.run?.boosts.slot || 0) >= 2, gain(3)),
      arrow(
        function* (g, p) {
          if ((g.run?.boosts.slot || 0) >= 3) yield* triple({ g, p })
        },
        child => child.choice === 'advance-card',
      ),
    ],
  },
  border_control: {
    abilities: activated(
      {
        terms: stop.terms,
        need: (g, p) =>
          duringRun(g) && g.run!.server === p.server ? undefined : msg('Only during a run on this server.'),
      },
      (g, p) => [{ kind: 'ability', ...stop, exec: () => border.resolve({ g, p }, g.trashAsCost(p)) }],
    ),
    subs: [
      function* (g, p) {
        g.gain('corp', g.servers.find(s => s.id === p.server)?.ice.length || 0)
      },
      end,
    ],
  },
}
const hostOnIce = termsOffer({ effect: msg('Choose a new host'), cost: msg('Pay {0}₡', 2) })
const iceHosts = (g: Game, p: Piece) => defenses(g).filter(q => p.host !== q && canHostOnIce(q, p))
const rehost = cardRule(
  'ika',
  function* ({ g, p, ice }: CardContext & { ice: Piece }): Flow {
    g.rehost(ice, p, p)
  },
  (child, { p }) => child.pays('runner', p, 2, 'ability'),
)
const host = ask(
  { card: 'ika', choose: 'host-ice' },
  ({ g, p }: CardContext) => g.pick('runner', msg('Choose ice'), iceHosts(g, p), false, p),
  function* (data, ice): Flow {
    if (ice) yield* rehost.resolve({ ...data, ice }, data.g.fund('runner', 2, { purpose: 'ability', target: data.p }))
  },
)
const hostedPump = cardRule(
  'baba_yaga',
  function* ({ g, p, amount, retained }: CardContext & { amount: number; retained: boolean }): Flow {
    if (retained && g.run) {
      const flags = g.run.flags
      g.boost(p, () => {
        const k = 'strength:' + p.uid
        flags[k] = (flags[k] || 0) + amount
      })
    } else g.boost(p, amount)
  },
  (child, { p }) => child.pays('runner', p, undefined, 'ability'),
)
const copiedAbilities: OfferAbility = (g, p, side, phase) => {
  if (side !== 'runner') return []
  const offers: Option[] = []
  for (const q of g.hosted(p)) {
    if (q === p || !q.faceup || !g.subtype(q, 'icebreaker')) continue
    const d = def(q)
    // The host, not the hosted program, pays, matches strength and breaks.
    const options = (d.abilities?.(g, p, side, phase) ?? []).map(o => grantAbility(g, q, o))
    for (const attachment of g.hosted(q))
      for (const o of def(attachment).grantHost?.(g, p, side, phase) ?? [])
        options.push(grantAbility(g, attachment, o))
    const b = d.breaker
    if (b) {
      const boost = printedPump(g, p, b, phase, b.pumpRun ? msg('this run') : undefined)
      if (boost && !boost.reason)
        options.push(grantAbility(g, q, {
          kind: 'ability',
          ...termsOffer(boost.terms),
          creditCost: boost.price,
          exec: () =>
            hostedPump.resolve(
              { g, p, amount: boost.amount, retained: !!b.pumpRun },
              g.fund('runner', boost.price, { purpose: 'ability', target: p }),
            ),
        }, 'pump'))
      const use = printedBreak(g, p, b, phase)
      if (use && !use.reason) {
        const price = use.price! - g.mod('breakFee', p) - (g.run?.flags.breakTax ?? 0)
        options.push(
          ...customBreak(
            b.type,
            use.count,
            () => undefined,
            price,
            () => g.fund('runner', price, { purpose: 'ability', target: p }),
            use.fixedBatch,
          )(g, p, side, phase).map(o => grantAbility(g, q, o, 'interface')),
        )
      }
    }
    for (const o of options)
      offers.push({
        ...o,
        terms: o.terms
          ? { ...o.terms, detail: joinMessages([cardName(q), ...(o.terms.detail ? [o.terms.detail] : [])]) }
          : undefined,
      })
  }
  return offers
}
export const breakersReverie: Record<string, Definition> = {
  tycoon: {
    ...breaker('barrier', 1, 2, 2, 3),
    when: { encounterEnd: (g, p) => !!g.run?.subs.some(s => s.broken && s.by === p) },
    on: { encounterEnd: gain(2) },
  },
  ika: {
    breaker: { ...breaker('sentry', 1, 2, 2, 3).breaker!, target: 'host' },
    abilities: activated(
      {
        terms: hostOnIce.terms,
        need: (g, p) => (iceHosts(g, p).length ? needPayment(g, 'runner', 2, 'ability', p) : msg('No eligible ice')),
      },
      (g, p) => [{ kind: 'ability', ...hostOnIce, creditCost: 2, exec: () => host({ g, p }) }],
    ),
  },
  baba_yaga: {
    hosts: {
      side: 'runner',
      installed: true,
      accepts: q => q.type === 'program' && q.subtypes.includes('icebreaker') && !q.subtypes.includes('ai'),
    },
    programHost: (g, _p, t) => t.card.type === 'program' && g.subtype(t, 'icebreaker') && !g.subtype(t, 'ai'),
    abilities: Object.assign(copiedAbilities, {
      unavailable: ((g, p, side, phase, restrict) =>
        side === 'runner'
          ? g
              .hosted(p)
              .filter(q => q.faceup && g.subtype(q, 'icebreaker'))
              .flatMap(q => [
                ...blockedBreaks(g, p, phase, def(q)),
                ...(def(q).abilities?.unavailable(g, p, side, phase, restrict) ?? []),
              ])
          : []) satisfies NonNullable<Definition['abilities']>['unavailable'],
    }),
  },
}
