import { placeOnDeck } from '../shared/deck.ts'
import { ask, cardRule } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { labeled, msg, serverName } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { orderAs } from '../../api.ts'
import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import * as corpTiming from '../shared/corpTiming.ts'
import { agendaGainOrder, agendaTarget, both, count, isCorp, once, paid } from '../shared/extras.ts'
import { moveGrid } from '../shared/resources.ts'

const gridTargets = (g: Game, p: Piece) =>
  g.servers.filter(
    (s) =>
      s.id !== p.server &&
      g.destinations(p).some((t) => s.id === t.id) &&
      !(p.card.subtypes.includes('region') && s.root.some((t) => t.card.subtypes.includes('region'))),
  )

const grids = (g: Game) =>
  g.installed('corp').filter((t) => t.card.type === 'upgrade' && t.rezzed && gridTargets(g, t).length)

const installed = (_g: Game, p: Piece) => p.zone === 'installed'

const pendingTags = (g: Game, p: Piece) => p.marks.scored === g.serial
const stealClicks = 1

export const agendaCards: Record<string, Definition> = {
  melies_city_luxury_line: {
    ai: { stealCost: { clicks: stealClicks } },
    canSteal: (g) => g.runner.clicks >= stealClicks,
    stealLabel: msg('spend 1 click'),
    beforeSteal: function* (g, p) {
      g.spendClicks('runner', stealClicks, p)
    },
    score: orderAs('fixed', function* (g) {
      g.changeClicks('corp', 1)
    }),
  },
  lotus_haze: {
    smartStop: corpTiming.beforeIceOrAccess,

    score: count(3),
    abilities: paid(
      { effect: msg('Move 1 rezzed upgrade to the root of another server'), cue: 'move' },
      msg('Move'),
      function* (g, p) {
        return yield* lotusUpgrade({ g, p })
      },
      agendaTarget(g => grids(g).length > 0, msg('No rezzed upgrade can move.')),
    ),
  },
  witch_hunt: {
    scoreEffect: pendingTags,
    ...both(function* (g, p) {
      p.marks.scored = g.serial
      yield* g.badPublicity(1)
    }),
    when: { actionEnd: pendingTags },
    on: {
      actionEnd: function* (g, p) {
        return yield* witchHuntRule.resolve({ action: 'remove-tags', g, p }, g.removeTags(g.runner.tags, p))
      },
    },
  },
  sacrifice_zone_expansion: {
    turnLimits: [
      turnLimit('Advancement bonus', 'first', installed),
      turnLimit('Meat damage', undefined, installed),
    ],
    faceup: true,
    when: {
      advance: (g, p, t) => t === p && p.marks.first !== g.serial,
      success: (g, p) =>
        p.zone === 'installed' && g.run?.server !== p.server && once(g, p) && p.counters.advancement > 0,
    },
    on: {
      advance: orderAs(agendaGainOrder, function* (g, p) {
        p.marks.first = g.serial
        yield* g.gainFrom(p, 3)
      }),
      success: function* (g, p) {
        return yield* sacrificeDamage({ g, p })
      },
    },
  },
  let_them_dream: {
    ai: { stolenPoints: { adjustment: -1 } },
    stolenActive: true,
    scoreEffect: 'runner',
    mod: { points: (g, p, t) => (p === t && !isCorp(g, p) ? -1 : 0) },
    score: function* (g, p) {
      return yield* dreamSearch({ g, p })
    },
  },
}

const lotusUpgrade = ask({ card: 'lotus_haze', choose: 'upgrade-to-move' },
  ({ g, p }: CardContext) => g.pick('corp', msg('Choose an upgrade to move'), grids(g), false, p, {
    verb: 'Move',
    hint: msg('Choose its new server next. The upgrade stays rezzed.'),
  }),
  function* ({ g }, t): Flow {
    if (!t) return
    return yield* lotusDestination({ g, t })
  })

type WitchHuntProgress =
  | CardContext & { action: 'remove-tags' }
  | { p: Piece; action: 'give-tags' }
const witchHuntRule = cardRule('witch_hunt', function* (state: WitchHuntProgress): Flow {
  switch (state.action) {
    case 'remove-tags': {
      const { g, p } = state
      return yield* witchHuntRule.resolve({ action: 'give-tags', p }, g.tag(3))
    }
    case 'give-tags': {
      const { p } = state
      delete p.marks.scored
      return
    }
  }
}, { owns: child =>
  child.event === 'removeTag' ? { action: 'remove-tags' } :
  child.tag ? { action: 'give-tags' } :
  false })

const sacrificeDamage = ask({ card: 'sacrifice_zone_expansion', choose: 'spend-advancement-for-damage' },
  ({ g, p }: CardContext) => g.yes('corp', msg('Remove an advancement to do 1 meat damage?'), p),
  function* ({ g, p }, answer): Flow {
    if (answer) {
      p.marks.used = g.serial
      p.counters.advancement--
      g.logBoard({ kind: 'counter', uid: p.uid, counter: 'advancement', amount: -1 }, L.corp(L.text('Corp spends {counter}', { counter: L.counter(1, 'advancement') }), L.card(p)))
      yield* g.damage(1, 'meat', p)
    }
  })

const dreamSearch = ask({ card: 'let_them_dream', choose: 'central-to-search' },
  ({ g, p }: CardContext) => g.choose(
    'corp',
    msg('Which central server will you search for an agenda?'),
    [
      { value: 'hq', ...labeled(msg('HQ')) },
      { value: 'rd', ...labeled(msg('R&D')) },
      { value: 'archives', ...labeled(msg('Archives')) },
      { value: 'decline', ...labeled(msg('Skip search')) },
    ],
    p,
    'targetServer',
  ),
  function* ({ g, p }, n): Flow {
    const zone = (['hand', 'deck', 'discard'] as const)[n]
    if (zone) return yield* dreamReveal({ g, p, zone })
  })

const lotusDestination = ask({ card: 'lotus_haze', choose: 'destination-server' },
  ({ g, t }: { g: Game; t: Piece }) => {
    const list = gridTargets(g, t)
    return g.choose(
      'corp',
      msg('Move to which root?'),
      list.map((s) => ({ value: s.id, ...labeled(serverName(s.label)) })),
      t,
      'moveUpgrade',
    )
  },
  function* ({ g, t }, answer): Flow {
    return yield* moveGrid(g, t, gridTargets(g, t)[answer].id)
  })

const dreamReveal = ask({ card: 'let_them_dream', choose: 'agenda-to-reveal' },
  ({ g, p, zone }: CardContext & { zone: 'hand' | 'deck' | 'discard' }) => g.pick(
    'corp',
    msg('Reveal an agenda'),
    g.corp[zone].filter((t) => t.card.type === 'agenda'),
    // CR 8.7.2e permits failing a filtered search only in a deck.
    zone === 'deck' || (g.cardPoolVersion ?? 4) < 6,
    p,
    {
      verb: 'Reveal',
      hint: msg('Then choose HQ or the bottom of R&D.'),
      declineLabel: zone === 'deck' ? 'Shuffle only' : 'Reveal none',
    },
  ),
  function* ({ g, zone }, t): Flow {
    if (zone === 'deck') g.shuffle('corp')
    if (t) {
      g.revealCards('corp', [t])
      return yield* placeRevealedAgendaChoice({ g, t })
    }
  })

const placeRevealedAgendaChoice = ask({ card: 'let_them_dream', choose: 'agenda-destination' },
  ({ g, t }: { g: Game; t: Piece }) => g.choose(
    'corp',
    msg('Where should the revealed agenda go?'),
    [
      { value: 'hq', mode: 'hq', ...labeled(msg(t.zone === 'hand' ? 'Keep in HQ' : 'Add to HQ')) },
      { value: 'bottom', mode: 'bottom', ...labeled(msg('Bottom of R&D')) },
    ],
    t,
  ),
  function* ({ g, t }, answer): Flow {
    if (answer) placeOnDeck(g, t, 'bottom')
    else g.move(t, 'hand')
  })
