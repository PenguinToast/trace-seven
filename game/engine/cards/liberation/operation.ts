import { cardName, labeled, msg, type Message } from '../../messages.ts'
import { selectCards } from '../shared/selection.ts'
import type { Definition, Effect, Flow, Game, Piece } from '../../api.ts'
import {
  C,
  R,
  actionChange,
  advanceable,
  agenda,
  drawWarning,
  hasTag,
  install,
  modes,
  reveal,
  sample,
  search,
  threat,
} from '../shared/events.ts'

const interfered = (g: Game) => !!(g.flags.lastSteal || g.flags.lastTrash)
const mindscapingCap = 3
const mindscapingDamage = (g: Game) => Math.min(g.runner.tags, mindscapingCap)

function* payAtThreat(g: Game, p: Piece, fee: number, benefit: Message, reason: 'giveTags' | 'removeClick' | 'shuffle' | 'gainClick'): Flow<boolean> {
  if (
    threat(g) >= 3 &&
    g.money(C) >= fee &&
    (yield* g.yes(C, msg('Pay {0} credits to {1}?', fee, benefit), p))
  ) {
    yield* g.fund(C, fee, { reason })
    return true
  }
  return false
}

export const operationCards: Record<string, Definition> = {
  greasing_the_palm: {
    play: function* (g, p) {
      yield* g.gainFrom(p, 5)
      const q = yield* install(g, C, g.corp.hand, 0, true, undefined, undefined, {
        prompt: msg('Install a card from HQ?'),
        hint: hasTag(g) ? msg('Then you may remove 1 tag to place an advancement counter on it.') : undefined,
        declineLabel: 'Skip install',
      })
      if (q && hasTag(g) && (yield* g.yes(C, msg('Remove 1 tag to place 1 advancement counter on {0}?', cardName(q.card.title)), p))) {
        yield* g.removeTags(1, p)
        g.placeAdvancement(q, 1, p)
      }
    },
  },
  mindscaping: {
    ai: { tagDamage: { max: mindscapingCap, perTag: true } },
    damageThreat: { requiresTag: true, applies: g => g.runner.hand.length < mindscapingDamage(g) },
    play: function* (g, p) {
      yield* modes(g, p, 1, {
        'gain-4-credits-draw-2-return-1-to-r-d': {
          ...labeled(msg('Gain 4₡, draw 2, then put 1 on top of R&D')),
          warning: drawWarning(g, 2),
          effect: function* (g) {
            g.gain(C, 4)
            yield* g.draw(C, 2)
            yield* g.emit('agendaOpCredit', p)
            const q = yield* g.pick(C, msg('Put on top of R&D'), g.corp.hand, false, undefined, { purpose: 'returnToDeck', verb: 'Put on top' })
            if (q) g.move(q, 'deck')
          },
        },
        'deal-net-damage-per-tag-up-to-3': {
          ...labeled(msg('Deal {0} net damage', mindscapingDamage(g))),
          warning: () => g.runner.tags ? undefined : msg('No tags'),
          effect: function* (g, p) {
            yield* g.damage(mindscapingDamage(g), 'net', p)
          },
        },
      })
    },
  },
  oppo_research: {
    canPlay: interfered,
    play: function* (g, p) {
      yield* g.tag(2)
      if (yield* payAtThreat(g, p, 5, msg('give 2 more tags'), 'giveTags')) yield* g.tag(2)
    },
  },
  your_digital_life: {
    play: function* (g, p) {
      yield* g.gainFrom(p, g.corp.hand.length)
    },
  },
  armed_asset_protection: {
    play: function* (g, p) {
      const types = new Set(g.corp.discard.filter((t) => t.faceup).map((t) => t.card.type))
      yield* g.gainFrom(p, 3 + types.size + (types.has('agenda') ? 2 : 0))
    },
  },
  pivot: {
    play: function* (g) {
      yield* search(g, C, (t) => agenda(t) || t.card.type === 'operation', {
        prompt: msg('Reveal an agenda or operation from R&D'),
        hint: threat(g) >= 3 ? msg('Add it to HQ. Then you may play or install any eligible card from HQ.') : msg('Add it to HQ and shuffle R&D.'),
        verb: 'Reveal',
      })
      if (threat(g) < 3) return
      const q = yield* g.pick(
        C,
        msg('Play or install from HQ?'),
        g.corp.hand.filter((t) => g.canPlay(t) || g.canInstall(t)),
        true,
        undefined,
        { purpose: 'install', hint: msg('Use any eligible card in HQ and pay its usual costs.'), declineLabel: 'Finish Pivot' },
      )
      if (q) {
        if (q.card.type === 'operation') yield* g.play(q)
        else yield* g.install(q)
      }
    },
  },
  active_policing: {
    canPlay: interfered,
    play: function* (g, p) {
      yield* install(g, C, g.corp.hand)
      actionChange(g, p, -1)
      if (yield* payAtThreat(g, p, 2, msg('remove another click'), 'removeClick')) actionChange(g, p, -1)
    },
  },
  corporate_hospitality: {
    play: function* (g, p) {
      g.gain(C, 6)
      yield* g.draw(C, 2)
      yield* g.emit('agendaOpCredit', p)
      const q = yield* g.pick(C, msg('Return a card to HQ'), g.corp.discard, false, undefined, { purpose: 'recover' })
      if (q) g.move(q, 'hand')
    },
  },
  bring_them_home: {
    canPlay: interfered,
    play: function* (g, p) {
      const list = sample(g, g.runner.hand, 2)
      reveal(g, list)
      if (list.length === 2 && g.random(2)) list.reverse()
      for (const t of list) g.move(t, 'deck')
      if (g.runner.hand.length && (yield* payAtThreat(g, p, 2, msg('shuffle another card away'), 'shuffle'))) {
        const set = sample(g, g.runner.hand, 1)
        reveal(g, set)
        g.move(set[0], 'deck')
        g.shuffle(R, { from: 'hand', count: 1 })
      }
    },
  },
  sudden_commandment: {
    play: function* (g, p) {
      const first = g.flags.mandates === 1
      yield* g.draw(C, 2)
      const q = yield* g.pick(
        C,
        msg('Play a non-terminal operation?'),
        g.corp.hand.filter((t) => g.canPlay(t) && !g.subtype(t, 'terminal')),
        true,
        undefined,
        { purpose: 'playOperation' },
      )
      if (q) yield* g.play(q)
      if (first && (yield* payAtThreat(g, p, 3, msg('gain a click'), 'gainClick'))) g.changeClicks('corp', 1, p)
    },
  },
  business_as_usual: {
    play: function* (g, p) {
      const targets = () => [...g.installed(C), ...g.rig].filter(t => t.counters.virus > 0)
      const label = (i: number) => {
        if (i === 1) return targets().length
          ? msg('Remove all virus counters from 1 card') : msg('Remove virus counters (none on the board)')
        return g.installed(C).some(advanceable)
          ? msg('Place 1 advancement on each of up to 2 cards') : msg('Place advancements (no eligible cards)')
      }
      const opts: Effect[] = [
        function* (g) {
          for (const t of yield* selectCards(
            g,
            C,
            msg('Add an advancement counter'),
            g.installed(C).filter(advanceable),
            2,
            { optional: true, purpose: 'advance', verb: 'Advance' },
          ))
            g.placeAdvancement(t, 1, p)
        },
        function* (g) {
          const q = yield* g.pick(
            C,
            msg('Remove all virus counters from which card?'),
            targets(), false, undefined, { verb: 'Clear viruses' },
          )
          if (q) delete q.counters.virus
        },
      ]
      const i = yield* g.choose(
        C,
        threat(g) >= 3 ? msg('Choose one effect. Then you may use the other.') : msg('Choose one effect'),
        [
          { value: 'advance', ...labeled(label(0)) },
          { value: 'remove-virus', ...labeled(label(1)) },
        ],
        p,
        'mode',
      )
      yield* opts[i](g, p)
      if (threat(g) >= 3 && (yield* g.yes(C, msg('Threat 3 · {0}?', label(1 - i)), p))) yield* opts[1 - i](g, p)
    },
  },
}
