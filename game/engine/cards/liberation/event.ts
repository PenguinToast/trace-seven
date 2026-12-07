import { choiceLabel } from '../../gameplayMessages.ts'
import { bypass, replaceBreach, secondRemoteRun } from '../shared/runs.ts'
import { selectCards } from '../shared/selection.ts'
import { publicCard } from '../../projection.ts'
import { encountersThisRun, isRunSource, runLimit } from '../../runLimits.ts'
import type { Definition } from '../../api.ts'
import { choosePrints, duringRun, optionalWhen, orderAs, registry } from '../../api.ts'
import {
  C,
  R,
  agenda,
  bottom,
  centralSite,
  counter,
  draw,
  freeRun,
  gain,
  hasTag,
  hwProg,
  install,
  modes,
  prog,
  rehostTrojan,
  remote,
  remove,
  reveal,
  run,
  runAt,
  runOn,
  sample,
  search,
  site,
  threat,
  trashHand,
} from '../shared/events.ts'

export const eventCards: Record<string, Definition> = {
  strike_fund: {
    when: { selfTrash: (_g, p) => !!p.marks.trashedFromHandOrDeck },
    play: gain(R, 4),
    trash: trashHand('Gain 2₡ for trashing Strike Fund?', gain(R, 2)),
  },
  the_price: {
    play: function* (g, p) {
      const set = g.runner.deck.slice(0, 4)
      yield* g.trashMany(set, R)
      yield* install(
        g,
        R,
        set.filter((t) => t.zone === 'discard'),
        3,
        true,
        undefined,
        p,
        { prompt: 'Install one of the cards just trashed?' },
      )
    },
  },
  chrysopoeian_skimming: {
    play: function* (g, p) {
      const q = yield* g.pick(C, 'Reveal an agenda from HQ?', g.corp.hand.filter(agenda), true, p, {
        verb: 'Reveal',
        declineLabel: 'Allow R&D peek',
        hint: 'If you reveal it, the Runner gains 1 click and draws 1 card. Otherwise they look at the top 3 cards of R&D.',
      })
      if (q) {
        g.revealCards(C, [q])
        g.changeClicks(R, 1, p)
        yield* g.draw(R, 1)
      } else
        g.report(
          { kind: 'reveal', side: R },
          'Top of R&D · ' +
            g.corp.deck
              .slice(0, 3)
              .map((c) => c.card.title)
              .join(', '),
          R,
        )
    },
  },
  s_dobrado: {
    runLimits: [
      runLimit('First ice bypass', encountersThisRun, isRunSource),
      runLimit('Second ice bypass', g => encountersThisRun(g) >= 2, (g, p) => isRunSource(g, p) && threat(g) >= 4),
    ],
    play: runOn(centralSite),
    when: {
      encounter: (g, p) => isRunSource(g, p) && (encountersThisRun(g) === 1 ||
        (encountersThisRun(g) === 2 && threat(g) >= 4)),
    },
    orderText: { encounter: g => encountersThisRun(g) === 1
      ? 'Bypass this ice for free.' : 'Spend 1 click to bypass this ice.' },
    on: {
      encounter: optionalWhen(g => encountersThisRun(g) === 1 || g.runner.clicks > 0, function* (g, p) {
        if (encountersThisRun(g) === 1) bypass(g, p)
        else if (yield* g.yes(R, 'Spend 1 click to bypass ' + g.run!.ice!.card.title + '?', p)) {
          g.changeClicks(R, -1, p, 'included')
          bypass(g, p, '1 click')
        }
      }),
    },
  },
  joy_ride: {
    readsStackOnSuccess: g => g.run?.server === 'rd',
    orderText: { success: 'Draw 5 cards.' },
    when: { success: (g) => g.run?.server === 'rd' },
    play: runAt('rd'),
    on: { success: orderAs('runnerDraw', draw(R, 5)) },
  },
  bahia_bands: {
    readsStackOnSuccess: () => true,
    creditFor: (_g, _p, k) => k === 'trash',
    play: freeRun,
    on: {
      success: function* (g, p) {
        yield* modes(g, p, 2, {
          'draw-2-cards': { label: 'Draw 2 cards', effect: draw(R, 2) },
          'install-at-a-1-credit-discount': {
            label: 'Install from your grip for 1₡ less',
            warning: () => g.runner.hand.some(t => g.canInstall(t, 1)) ? undefined : 'Nothing to install',
            effect: function* (g) {
              yield* install(g, R, g.runner.hand, 1, false)
            },
          },
          'remove-1-tag': {
            label: 'Remove 1 tag',
            warning: () => g.runner.tags ? undefined : 'No tags',
            effect: function* (g, p) {
              yield* g.removeTags(1, p)
            },
          },
          'get-4-credits-for-trashing': {
            label: '4₡ for trash costs this run',
            effect: function* (g, p) {
              g.store(p, 4)
            },
          },
        })
      },
    },
  },
  eye_for_an_eye: {
    tagsBeforeAccess: success => success === 'hq',
    accessBonus: (_g, _p, { success }) => success === 'hq' ? 1 : 0,
    when: { success: (g) => g.run?.server === 'hq' },
    canPlay: (g) => !hasTag(g),
    play: runAt('hq'),
    on: {
      success: function* (g) {
        yield* g.tag(1)
        if (g.run?.server === 'hq') g.run.extra++
      },
    },
    accessAbilities: (g, p, t) =>
      g.runner.hand.length > g.mod('trashGrip', t)
        ? [
            {
              kind: 'choice',
              label: 'Trash a card from your grip to trash this card · Eye for an Eye',
              pickVerb: 'Trash this + 1 from grip',
              exec: function* () {
                const q = yield* g.pick(R, 'Trash 1 from your grip to trash ' + t.card.title, g.runner.hand, false, undefined, { purpose: 'trash' })
                if (q) {
                  yield* g.trash(q)
                  yield* g.trash(t, true)
                }
              },
            },
          ]
        : [],
  },
  privileged_access: {
    breachPreview: { from: 'archives' },
    canPlay: (g) => !hasTag(g),
    play: runAt('archives'),
    when: { tag: (_g, p, source) => p === source, replaceBreach: g => g.run?.server === 'archives' },
    on: {
      replaceBreach: function* (g, p) {
        replaceBreach(g, p)
        yield* g.tag(1, false, p)
      },
      tag: function* (g, p) {
        const options = {
          'install-a-resource': {
            label: 'Install a resource from the heap for 2₡ less',
            warning: () => g.runner.discard.some(t => t.card.type === 'resource' && g.canInstall(t, 2)) ? undefined : 'No eligible resource',
            effect: function* () {
              yield* install(
                g,
                R,
                g.runner.discard.filter((q) => q.card.type === 'resource'),
                2, true, undefined, undefined, { prompt: 'Install a resource from your heap?' },
              )
            },
          },
          'install-a-program': {
            label: 'Install a program from the heap',
            warning: () => g.runner.discard.some(t => prog(t) && g.canInstall(t)) ? undefined : 'No eligible program',
            effect: function* () {
              yield* install(g, R, g.runner.discard.filter(prog), 0, true, undefined, undefined, {
                prompt: 'Install a program from your heap?',
              })
            },
          },
        }
        if (threat(g) >= 3) yield* modes(g, p, 2, options, { first: 'Choose the order. You can skip either install.' })
        else yield* options['install-a-resource'].effect()
      },
    },
  },
  meeting_of_minds: {
    play: function* (g, p) {
      const sub = (yield* g.choose(
        R,
        'Choose a subtype. You can fetch one resource, then reveal cards for 1₡ each.',
        [
          { value: 'connection', label: 'Connection' },
          { value: 'virtual', label: 'Virtual' },
        ],
        p,
      ))
        ? 'virtual'
        : 'connection'
      if (yield* g.yes(R, 'Search your stack for a ' + sub + ' resource before revealing from your grip?', p))
        yield* search(g, R, (q) => q.card.type === 'resource' && g.subtype(q, sub), { prompt: 'Find a ' + sub + ' resource' })
      const list = yield* selectCards(
        g,
        R,
        'Reveal ' + sub + ' cards for 1₡ each',
        g.runner.hand.filter((q) => g.subtype(q, sub)),
        g.runner.hand.length,
        { optional: true, verb: 'Reveal', gain: () => 1, hint: 'Show them to the Corp. They stay in your grip.' },
      )
      reveal(g, list)
      g.gain(R, list.length)
    },
  },
  window_of_opportunity: {
    choice: (g, p) => {
      const card = g.installed(C).find(t => p.marks[t.uid] && !t.rezzed)
      if (card) return { card, effect: 'The Corp may rez this ice for free when the run ends.' }
    },
    play: function* (g, p) {
      yield* install(g, R, g.runner.hand.filter(hwProg), 0, true, undefined, undefined, {
        prompt: 'Install a program or hardware before the run?',
        hint: 'Then choose a server and derez 1 ice there if you can.',
      })
      yield* run(g, p, undefined, { prompt: 'Where will you run and derez ice?' })
    },
    on: {
      runStart: orderAs(g => site(g)?.ice.some(t => t.rezzed) ? undefined : 'noTargets', function* (g, p) {
        const q = yield* g.pick(R, 'Derez 1 ice on ' + site(g)!.label, site(g)!.ice.filter(t => t.rezzed), false, undefined, {
          purpose: 'derez', hint: 'The Corp may pay to rez it again on approach, or rez it for free when the run ends.',
        })
        if (q) {
          p.marks[q.uid] = 1
          q.rezzed = false
          yield* g.emit('derez', q)
        }
      }),
      runEnd: orderAs((g, p) => g.installed(C).some(t => p.marks[t.uid] && !t.rezzed) ? undefined : 'unavailable', function* (g, p) {
        const q = g.installed(C).find((t) => p.marks[t.uid] && !t.rezzed)
        if (q && (yield* g.yes(C, 'Rez ' + q.card.title + ' for free?', p))) yield* g.rez(q, Infinity)
      }),
    },
  },
  burner: {
    breachPreview: { from: 'hq', revealsPile: true },
    play: runAt('hq'),
    when: { replaceBreach: g => g.run?.server === 'hq' },
    on: {
      replaceBreach: function* (g, p) {
        replaceBreach(g, p)
        const list = sample(g, g.corp.hand, 3)
        reveal(g, list)
        const total = Math.min(2, list.length)
        let placed: { name: string; bottom: boolean } | undefined
        for (let i = 0; i < total; i++) {
          const hint = placed
            ? placed.name + ' is on the ' + (placed.bottom ? 'bottom' : 'top') + ' of R&D.'
            : 'Choose a card, then put it on top or bottom. Any card left over stays in HQ.'
          const idx = yield* choosePrints(R, 'Move a card to R&D · ' + (i + 1) + ' of ' + total, list, undefined, undefined, { hint })
          const q = list.splice(idx, 1)[0]
          const toBottom = !!(yield* g.choose(R, 'Where in R&D should ' + q.card.title + ' go?', [
            { value: 'top', ...(placed && !placed.bottom
              ? choiceLabel({ kind: 'placement', bottom: false, card: placed.name }) : { label: 'Top' }) },
            { value: 'bottom', ...(placed?.bottom
              ? choiceLabel({ kind: 'placement', bottom: true, card: placed.name }) : { label: 'Bottom' }) },
          ]))
          if (toBottom) bottom(g, q)
          else g.move(q, 'deck')
          placed = { name: q.card.title, bottom: toBottom }
        }
      },
    },
  },
  spree: {
    smartStop: ({ game: g, window }) => {
      const ice = g.run?.ice
      return (
        window === 'approach-ice' &&
        !!ice &&
        g.rig.some(
          (p) =>
            g.subtype(p, 'trojan') &&
            p.host !== ice &&
            (ice.rezzed || registry[p.id].installBefore === 'rez'),
        )
      )
    },

    play: runOn(undefined, { before: function* (_g, p) { counter(p, 3, 'power') } }),
    abilities: (g, p, s) =>
      s === R && p.counters.power > 0 && site(g)?.ice.length && g.rig.some((t) => g.subtype(t, 'trojan'))
        ? [
            {
              kind: 'ability',
              label: 'Spend 1 power counter to move an installed trojan',
              exec: function* () {
                const q = yield* g.pick(
                  R,
                  'Move a trojan to ice on ' + site(g)!.label,
                  g.rig.filter((t) => g.subtype(t, 'trojan')),
                  false,
                  undefined,
                  { verb: 'Move', hint: 'Then choose its host. The trojan keeps its counters.' },
                )
                if (q) {
                  counter(p, -1, 'power')
                  const host = yield* g.pick(R, 'Host ' + q.card.title + ' on which ice?', site(g)!.ice,
                    false, undefined, { purpose: 'hostOnIce' })
                  if (host) {
                    rehostTrojan(q, host)
                    const trojan = publicCard(q) ? q.card.title : 'a trojan'
                    const ice = publicCard(host) ? host.card.title : 'ice on ' + site(g)!.label
                    g.log('Runner spends 1 power counter to move ' + trojan + ' to ' + ice + ' · ' + p.card.title)
                  }
                }
              },
            },
          ]
        : [],
  },
  trick_shot: {
    accessBonus: (_g, p, { success }) => success === 'rd' && !p.marks.again ? 1 : 0,
    creditFor: duringRun,
    play: runAt('rd', function* (g, p) { g.store(p, 4) }),
    when: {
      runEnd: (g, p) => g.run?.source === p && !p.marks.again && g.servers.some(remote),
      success: (g, p) => !p.marks.again && g.run?.server === 'rd',
    },
    on: {
      runEnd: secondRemoteRun,
      success: orderAs('fixed', function* (g, p) {
        g.store(p, 2)
        g.run!.extra++
      }),
    },
  },
  ashen_epilogue: {
    play: function* (g, p) {
      for (const q of [...g.runner.hand, ...g.runner.discard]) g.move(q, 'deck')
      g.shuffle(R)
      for (const q of g.runner.deck.slice(0, 5)) remove(g, q)
      yield* g.draw(R, 5)
      remove(g, p)
    },
  },
}
