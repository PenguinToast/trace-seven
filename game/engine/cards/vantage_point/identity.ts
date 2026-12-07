import { after, follow } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { cardName, joinMessages, labeled, msg } from '../../messages.ts'
import { orderAs } from '../../api.ts'
import type { Definition, Effect, Flow, Game, Piece } from '../../api.ts'
import { C, R, central, first, identityAbility, look, type } from '../shared/characters.ts'

const inspectTop: Effect = orderAs(g => g.corp.deck.length ? 'soloChoice' : 'noTargets', function* (g, p) {
  look(g, p, g.corp.deck.slice(0, 1))
})

export const identityCards: Record<string, Definition> = {
  virtual_intelligence_p_i_you_can_call_me_vic: {
    ...identityAbility(
      { caption: 'Draw 1 · −1 tag', clickCost: 1, creditCost: 1, oncePerTurn: true },
      'Pay 1 · draw 1 and remove 1 tag',
      function* (g, p) {
        return yield* follow(g.draw(R, 1), virtualIntelligencePIYouCanCallMeVicAfterDraw, { g, p })
      },
    ),
  },
  hiram_0mission_svensson_shadow_of_the_past: {
    when: {
      install: (g, p, t) => type(t, 'hardware'),
      trash: (g, p, t) => !t?.marks.byCorp && !t?.marks.byGame && type(t, 'hardware'),
    },
    on: { install: inspectTop, trash: inspectTop },
  },
  melies_u_only_the_brightest: {
    choice: (_g, p) => {
      if (p.marks.secret && !p.marks.face) return {
        server: central[p.marks.secret - 1], secret: true,
        effect: msg('Secret campus. If the first successful central run is here, you may trash the top of R&D to recover a card.'),
      }
    },
    when: {
      success: (g, p) => !p.marks.face && central.includes(g.run!.server),
      actionEnd: (g, p) => g.active === R && !p.marks.face,
    },
    on: {
      turnEnd: orderAs(g => g.active === C ? 'assignment' : 'fixed', function* (g, p) {
        if (g.active === R) {
          p.marks.face = 0
          delete p.marks.secret
          return
        }
        const campus = g.choose(
          C,
          msg('Secretly choose a campus'),
          p.card.faces.map((f, i) => ({
            value: i,
            mode: central[i],
            ...labeled(joinMessages([cardName(f.title), msg(['HQ', 'R&D', 'Archives'][i])])),
          })),
          p,
        )
        return yield* follow(campus, selectedCampus, { p })
      }),
      success: function* (g, p) {
        p.marks.face = p.marks.secret || 1
        g.disclose()
        g.log(L.event(L.text('Méliès flips to {card}', { card: L.card(p.card.faces[p.marks.face - 1].title) })))
        if (g.run!.server !== central[p.marks.face - 1] || !g.corp.deck.length) return
        const top = g.corp.deck[0]
        return yield* follow(g.yes(C, msg('Trash {0} from R&D?', cardName(top.card.title)), top), meliesUOnlyTheBrightestOnSuccessAfterYes, { g, p, top })
      },
      actionEnd: orderAs('fixed', function* (g) {
        g.gain(C, 1)
      }),
    },
  },
  editorial_division_ad_nihilum: first('R&D search', 'badPub', function* (g, p) {
    return yield* follow(g.yes(C, msg('Search R&D?'), p), editorialDivisionAdNihilumAfterYes, { g, p })
  }),
}

const virtualIntelligencePIYouCanCallMeVicAfterDraw = after('virtual_intelligence_p_i_you_can_call_me_vic', 'after-draw',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    yield* g.removeTags(1, p)
  })

const meliesUOnlyTheBrightestOnSuccessAfterYes = after('melies_u_only_the_brightest', 'on-success-after-yes',
  function* ({ g, p, top }: { g: Game; p: Piece; top: Piece }, answer: boolean): Flow {
    if (answer) {
      return yield* follow(g.trash(top), meliesUOnlyTheBrightestOnSuccessAfterTrash, { g, p })
    }
  })

const editorialDivisionAdNihilumAfterYes = after('editorial_division_ad_nihilum', 'after-yes',
  function* ({ g, p }: { g: Game; p: Piece }, answer: boolean): Flow {
    if (answer) {
      return yield* follow(g.pick(
        C,
        msg('Reveal a card'),
        g.corp.deck.filter(
          (c) => !type(c, 'agenda') && (type(c, 'black ops') || type(c, 'gray ops') || type(c, 'liability')),
        ),
        true,
        p,
      ), editorialDivisionAdNihilumAfterPick, { g })
    }
  })

const meliesUOnlyTheBrightestOnSuccessAfterTrash = after('melies_u_only_the_brightest', 'on-success-after-trash',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    return yield* follow(g.pick(C, msg('Return a card to HQ'), g.corp.discard, false, p, { purpose: 'recover' }), meliesUOnlyTheBrightestOnSuccessAfterPick, { g })
  })

const editorialDivisionAdNihilumAfterPick = after('editorial_division_ad_nihilum', 'after-pick',
  function* ({ g }: { g: Game }, c: Piece | undefined): Flow {
    if (c) {
      g.revealCards('corp', [c])
      g.move(c, 'hand')
    }
    g.shuffle(C)
  })

const meliesUOnlyTheBrightestOnSuccessAfterPick = after('melies_u_only_the_brightest', 'on-success-after-pick',
  function* ({ g }: { g: Game }, t: Piece | undefined): Flow {
    if (t) g.move(t, 'hand')
  })

const selectedCampus = after('melies_u_only_the_brightest', 'select-campus',
  function* ({ p }: { p: Piece }, campus: number): Flow { p.marks.secret = campus + 1 })
