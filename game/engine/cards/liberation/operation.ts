import type { Definition, Effect, Flow, Game, Piece } from '../../api.ts'
import {
  C,
  R,
  actionChange,
  advanceable,
  agenda,
  hasTag,
  install,
  modes,
  reveal,
  sample,
  search,
  select,
  threat,
} from '../shared/events.ts'

const interfered = (g: Game) => !!(g.flags.lastSteal || g.flags.lastTrash)

function* payAtThreat(g: Game, p: Piece, fee: number, benefit: string): Flow<boolean> {
  if (
    threat(g) >= 3 &&
    g.money(C) >= fee &&
    (yield* g.yes(C, 'Pay ' + fee + ' credits to ' + benefit + '?', p))
  ) {
    yield* g.fund(C, fee)
    return true
  }
  return false
}

export const operationCards: Record<string, Definition> = {
  greasing_the_palm: {
    play: function* (g, p) {
      yield* g.gainFrom(p, 5)
      const q = yield* install(g, C, g.corp.hand)
      if (q && hasTag(g) && (yield* g.yes(C, 'Remove a tag for an advancement?', p))) {
        yield* g.removeTags(1, p)
        g.placeAdvancement(q, 1, p)
      }
    },
  },
  mindscaping: {
    play: function* (g, p) {
      yield* modes(g, p, 1, {
        'gain-4-credits-draw-2-return-1-to-r-d': {
          label: 'Gain 4 credits, draw 2, return 1 to R&D',
          effect: function* (g) {
            g.gain(C, 4)
            yield* g.draw(C, 2)
            yield* g.emit('agendaOpCredit', p)
            const q = yield* g.pick(C, 'Put on top of R&D', g.corp.hand, false, undefined, { purpose: 'returnToDeck' })
            if (q) g.move(q, 'deck')
          },
        },
        'deal-net-damage-per-tag-up-to-3': {
          label: 'Deal net damage per tag, up to 3',
          effect: function* (g, p) {
            yield* g.damage(Math.min(g.runner.tags, 3), 'net', p)
          },
        },
      })
    },
  },
  oppo_research: {
    canPlay: interfered,
    play: function* (g, p) {
      yield* g.tag(2)
      if (yield* payAtThreat(g, p, 5, 'give 2 more tags')) yield* g.tag(2)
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
      yield* search(g, C, (t) => agenda(t) || t.card.type === 'operation')
      if (threat(g) < 3) return
      const q = yield* g.pick(
        C,
        'Play or install from HQ?',
        g.corp.hand.filter((t) => g.canPlay(t) || g.canInstall(t)),
        true,
        undefined,
        { purpose: 'install' },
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
      actionChange(g, -1)
      if (yield* payAtThreat(g, p, 2, 'remove another click')) actionChange(g, -1)
    },
  },
  corporate_hospitality: {
    play: function* (g, p) {
      g.gain(C, 6)
      yield* g.draw(C, 2)
      yield* g.emit('agendaOpCredit', p)
      const q = yield* g.pick(C, 'Return a card to HQ', g.corp.discard, false, undefined, { purpose: 'recover' })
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
      if (g.runner.hand.length && (yield* payAtThreat(g, p, 2, 'shuffle another card away'))) {
        const set = sample(g, g.runner.hand, 1)
        reveal(g, set)
        g.move(set[0], 'deck')
        g.shuffle(R)
      }
    },
  },
  sudden_commandment: {
    play: function* (g, p) {
      const first = g.flags.mandates === 1
      yield* g.draw(C, 2)
      const q = yield* g.pick(
        C,
        'Play a non-terminal operation?',
        g.corp.hand.filter((t) => g.canPlay(t) && !g.subtype(t, 'terminal')),
        true,
        undefined,
        { purpose: 'playOperation' },
      )
      if (q) yield* g.play(q)
      if (first && (yield* payAtThreat(g, p, 3, 'gain a click'))) g.corp.clicks++
    },
  },
  business_as_usual: {
    play: function* (g, p) {
      const opts: Effect[] = [
        function* (g) {
          for (const t of yield* select(
            g,
            C,
            'Add an advancement counter',
            g.installed(C).filter(advanceable),
            2,
            true,
            false,
            'advance',
          ))
            g.placeAdvancement(t, 1, p)
        },
        function* (g) {
          const q = yield* g.pick(
            C,
            'Remove virus counters',
            [...g.installed(C), ...g.rig].filter((t) => t.counters.virus > 0),
          )
          if (q) delete q.counters.virus
        },
      ]
      const i = yield* g.choose(
        C,
        p.card.title,
        [
          { value: 'advance', label: 'Add advancements' },
          { value: 'remove-virus', label: 'Remove virus counters' },
        ],
        p,
      )
      yield* opts[i](g, p)
      if (threat(g) >= 3 && (yield* g.yes(C, 'Resolve the other mode?', p))) yield* opts[1 - i](g, p)
    },
  },
}
