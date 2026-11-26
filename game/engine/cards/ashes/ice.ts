import { conditional, risk } from '../../encounterData.ts'
import type { Definition, Effect, Game, Piece } from '../../api.ts'
import { orderAs, choosePrints } from '../../api.ts'
import { amounts, link } from '../shared/events.ts'
import {
  adv,
  bounce,
  chain,
  core,
  counter,
  defenses,
  eligible,
  end,
  gain,
  installFrom,
  is,
  loss,
  oncePass,
  payEnd,
  tag,
  trash,
  trashNonSpecialist,
} from '../shared/ice.ts'

const chooseType: Effect = function* (g, p) {
  g.run!.boosts['choice:' + p.uid] = yield* g.choose(
    'corp',
    'Choose a Runner card type',
    [
      { value: 'event', label: 'Event' },
      { value: 'program', label: 'Program' },
      { value: 'hardware', label: 'Hardware' },
      { value: 'resource', label: 'Resource' },
    ],
    p,
  )
}

const chosen = (g: Game, p: Piece) =>
  ['event', 'program', 'hardware', 'resource'][g.run?.boosts['choice:' + p.uid] ?? -1] ?? 'none'

const reveal: Effect = function* (g, p) {
  g.revealCards('runner', g.runner.hand)
  const options = g.runner.hand.filter((t) => is(t, chosen(g, p)))
  if (!options.length) return
  const i = yield* choosePrints('corp', 'Trash a revealed card', options, p, 'Decline')
  const q = options[i]
  if (q) yield* g.trash(q)
}

const chosenDamage: Effect = risk({ damage: 2 }, function* (g, p) {
  const hit = yield* g.damage(1, 'net', p)
  if (hit.some((q) => is(q, chosen(g, p)))) yield* g.damage(1, 'net', p)
})

const trace = (base: number, fx: Effect): Effect =>
  risk(conditional(fx, 'conditional'), function* (g, p) {
    g.flags.trace = base
    yield* g.emit('beforeTrace', p)
    const range = (n: number) => Array.from({ length: n + 1 }, (_, i) => String(i))
    const corp = yield* g.choose(
      'corp',
      'Trace ' + g.flags.trace + ' · spend credits',
      range(g.money('corp')),
      p,
    )
    yield* g.fund('corp', corp)
    const value = corp + g.flags.trace
    const runner = yield* g.choose(
      'runner',
      'Trace ' + value + ' vs link ' + link(g) + ' · spend credits',
      range(g.money('runner')),
      p,
    )
    yield* g.fund('runner', runner)
    const success = runner + link(g) < value
    g.log('Trace ' + (success ? 'successful' : 'unsuccessful'))
    if (success) yield* fx(g, p)
  })

const winchester = [
  { label: 'Trace 4. If successful, trash 1 program.', effect: trace(4, trash('program')) },
  { label: 'Trace 3. If successful, trash 1 hardware.', effect: trace(3, trash('hardware')) },
  { native: false, label: 'Trace 3. If successful, end the run.', effect: trace(3, end) },
]
const winchesterPrinted = winchester.slice(0, 2)

export const iceCards: Record<string, Definition> = {
  hagen: { strength: (g) => -eligible(g, 'icebreaker').length, subs: [trashNonSpecialist, end] },
  saisentan: {
    encounter: chooseType,
    subs: [chosenDamage, chosenDamage, chosenDamage],
    when: {
      trash: (g, p, t) =>
        g.run?.ice === p && !!g.run.boosts.addedSub && !!t?.marks.damage && is(t, chosen(g, p)),
    },
    on: {
      trash: function* (g, p) {
        const b = g.run!.boosts
        b.addedSub = 0
        yield* g.damage(1, 'net', p)
        b.addedSub = 1
      },
    },
  },
  congratulations: {
    when: { passIce: (g, p, t) => p === t },

    on: { passIce: oncePass(gain(1)) },
    subs: [
      risk({ credit: true }, function* (g) {
        g.gain('corp', 2)
        g.gain('runner', 1)
      }),
    ],
  },
  loot_box: {
    subs: [
      payEnd(2),
      risk({ selfTrash: true }, function* (g, p) {
        const cards = g.runner.deck.slice(0, 3)
        if (cards.length) {
          g.revealCards('corp', cards)
          const i = yield* choosePrints('corp', 'Choose a card for the Runner to take', cards, p)
          const q = cards[i]
          g.gain('corp', q.card.cost ?? 0)
          g.move(q, 'hand')
        }
        g.shuffle('runner')
        yield* g.trash(p)
      }),
    ],
  },
  afshar: { maxPrintedBreak: (g, p) => (p.server === 'hq' ? 1 : Infinity), subs: [loss(2), end] },
  sandstone: {
    strength: (g, p) => -(p.counters.virus ?? 0),
    encounter: function* (g, p) {
      counter(p, 'virus', 1)
    },
    subs: [end],
  },
  trebuchet: {
    rez: function* (g) {
      yield* g.badPublicity(1)
    },
    subs: [
      trash(),
      trace(6, risk({ noSteal: true }, function* (g) {
        if (g.run) {
          g.run.flags.noSteal = 1
          g.run.flags.noTrash = 1
        }
      })),
    ],
  },
  rime: {
    rezAsNonIce: (g, p) => g.run?.server === p.server,
    mod: { strength: (g, p, t) => (is(t, 'ice') && t?.server === p.server ? 1 : 0) },
    subs: [loss(1)],
  },
  drafter: {
    subs: [
      function* (g, p) {
        const q = yield* g.pick(
          'corp',
          'Return an Archives card to HQ',
          g.corp.discard,
          true,
          p,
          { purpose: 'recover' },
        )
        if (q) g.move(q, 'hand')
      },
      installFrom(true, true),
    ],
  },
  tyr: {
    iceBreakCost: -1,
    on: {
      iceBreakClick: orderAs((_g, p, t) => t !== p ? 'inert' : 'fixed', function* (g, p, t) {
        if (t !== p) return
        g.flags.nextClicks = (g.flags.nextClicks ?? 0) + 1
      }),
    },
    subs: [core(2), chain(trash(), gain(3)), end],
  },
  engram_flush: { encounter: chooseType, subs: [reveal, reveal] },
  konjin: {
    encounter: function* (g, p) {
      const choice = (s: 'corp' | 'runner') =>
        g.choose(
          s,
          'Psi game · secretly bid credits',
          amounts(Math.min(2, g.money(s))),
          p,
          'psiBid',
        )
      // Neither pool, log nor projection changes until both bids are locked.
      const corp = yield* choice('corp')
      const runner = yield* choice('runner')
      yield* g.fund('corp', corp)
      yield* g.fund('runner', runner)
      g.log('Psi game · Corp bid ' + corp + ', Runner bid ' + runner)
      if (corp !== runner) {
        const q = yield* g.pick(
          'corp',
          'Force an encounter with another rezzed ice',
          defenses(g).filter((t) => t.rezzed && t !== p),
          true,
          p,
        )
        if (q) yield* g.encounterIce(q)
      }
    },
  },
  f2p: {
    iceBreakCost: 2,
    maxBreak: (g, p, b) => (p === b && g.runner.tags > 0 ? 0 : Infinity),
    subs: [bounce, tag()],
  },
  gold_farmer: {
    when: { break: (g, p) => p === g.run?.ice },
    on: {
      break: function* (g, p) {
        if (g.run?.ice !== p) return
        const n = g.run.subs.filter((s) => s.broken && s.native).length
        const paid = g.run.boosts['gold:' + p.uid] ?? 0
        g.run.boosts['gold:' + p.uid] = n
        for (let i = paid; i < n; i++) yield* loss(1)(g, p)
      },
    },
    subs: [payEnd(3), payEnd(3)],
  },
  akhet: {
    advanceable: true,
    strength: (g, p) => (adv(p) >= 3 ? 3 : 0),
    maxPrintedBreak: (g, p) => (adv(p) >= 3 ? 1 : Infinity),
    subs: [
      risk({ credit: true }, function* (g, p) {
        g.gain('corp', 1)
        const q = yield* g.pick(
          'corp',
          'Place 1 advancement counter',
          [...g.installed('corp'), ...g.installed('runner')],
          false,
          p,
          { purpose: 'advance' },
        )
        if (q) counter(q, 'advancement', 1)
      }),
      end,
    ],
  },
  colossus: {
    advanceable: true,
    strength: (g, p) => adv(p),
    subs: [
      risk({ tag: true }, function* (g, p) {
        yield* g.tag(adv(p) >= 3 ? 2 : 1)
      }),
      risk({ trash: true }, function* (g, p) {
        const types = adv(p) >= 3 ? ['program', 'resource'] : ['program']
        const targets: Piece[] = []
        for (const type of types) {
          const q = yield* g.pick(
            'corp',
            'Trash an installed ' + type,
            eligible(g, type),
            false,
            p,
            { purpose: 'trash' },
          )
          if (q) targets.push(q)
        }
        yield* g.trashMany(targets, 'corp')
      }),
    ],
  },
  winchester: {
    previewSubs: winchester.map(s => s.effect),
    subs: (g, p) => p.server === 'hq' ? winchester : winchesterPrinted,
    printedSubs: () => winchesterPrinted,
  },
}
