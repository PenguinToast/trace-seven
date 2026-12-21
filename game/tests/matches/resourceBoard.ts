import assert from 'node:assert/strict'
import { decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import type { Action, MissionSetup } from '../../types.ts'
import { actions, branches, move, ruleAt } from './driver.ts'

// The undealt copies are predictable. Both seats keep and play from
// this deal. Even payments, passes and intervening turns use saved keys.
export function deal(
  rig: string[],
  hand: string[] = [],
  setup: MissionSetup = {},
  stack = 'sure_gamble',
  rd = 'hedge_fund',
  identities: { runner?: string; corp?: string } = {},
) {
  const listed = (base: string, extra: string[]) => {
    const cards: Record<string, number> = { [base]: 16 }
    for (const id of extra) cards[id] = (cards[id] ?? 0) + 1
    return cards
  }
  const servers = (setup.servers ?? []).flatMap(s => [...(s.root ?? []), ...(s.ice ?? [])])
  const corp = listed(rd, [...servers, ...(setup.corp?.hand ?? []), ...(setup.corp?.discard ?? [])])
  const runner = listed(stack, [...rig, ...hand, ...(setup.runner?.discard ?? [])])
  const g = new Match(
    'resources',
    { ...decks['starter-corp'], identity: identities.corp ?? decks['starter-corp'].identity, cards: corp },
    { ...decks['starter-runner'], identity: identities.runner ?? decks['starter-runner'].identity, cards: runner },
    {
      setup: {
        ...setup,
        rig,
        runner: { credits: 20, hand, ...setup.runner },
      },
    },
  )
  move(g, a => a.kind === 'keep')
  move(g, a => a.kind === 'keep')
  return g
}

export function until(g: Match, stop: () => boolean) {
  for (let i = 0; i < 60 && !stop(); i++) {
    const menu = actions(g)
    const what = g.decisionState().choice.choose
    let fallback = menu.find(a => a.kind === 'continue' || a.kind === 'end-turn')
    if (what === 'access-card') fallback = menu.find(a => a.access === 'leave') ?? menu[0]
    else if (what === 'discard-to-hand-size') fallback = menu.at(-1)
    else if (what === 'trigger-order') fallback = menu[0]
    else if (g.actingSeat === 'corp') fallback ??= menu.find(a => a.kind === 'credit')
    if (!fallback) assert.fail(ruleAt(g) + ': ' + menu.map(a => a.kind + ' ' + a.label).join(', '))
    move(g, fallback)
  }
  if (!stop()) assert.fail(ruleAt(g))
}

export const ready = (g: Match) =>
  until(g, () => g.actingSeat === 'runner' && g.decisionState().choice.choose === 'action')

export const installed = (g: Match, id: string) => g.rig.find(p => p.id === id)!

export function act(g: Match, id: string, kind: 'ability' | 'play' = 'ability', match?: RegExp) {
  ready(g)
  const p = (kind === 'play' ? g.runner.hand : g.rig).find(p => p.id === id)!
  move(g, a => a.kind === kind && a.card === p.uid && (!match || match.test(a.label)))
  return p
}

export function pick(g: Match, rule: string, answer: string | ((a: Action) => boolean)) {
  until(g, () => ruleAt(g) === rule)
  const selected = typeof answer === 'string' ? branches(g).answers.get(answer) : actions(g).find(answer)
  if (!selected)
    assert.fail(
      rule +
        ': ' +
        actions(g)
          .map(a => a.label)
          .join(', '),
    )
  move(g, selected)
}

export function run(g: Match, server: string) {
  ready(g)
  move(g, a => a.kind === 'run' && a.server === server)
}

export const optional = ['yes', 'no'] as const

export const targets = ['#target', 'decline'] as const

export function endRunner(g: Match) {
  ready(g)
  while (g.runner.clicks > 0) move(g, a => a.kind === 'credit')
  move(g, a => a.kind === 'end-turn')
}

export const remote = { servers: [{ id: 'remote1', root: ['pad_campaign'] }] }

export const agenda = { servers: [{ id: 'remote1', root: ['offworld_office'] }] }

export function paid(g: Match, id: string) {
  const activate = (a: Action) => a.kind === 'ability' && a.card === installed(g, id).uid
  until(g, () => actions(g).some(activate))
  move(g, activate)
}

export const centrals = ['hq', 'rd', 'archives']

export const walls = centrals.map(id => ({ id, ice: ['ice_wall'] }))

export function rezIce(g: Match) {
  const activate = (a: Action) => a.kind === 'rez'
  until(g, () => actions(g).some(activate))
  move(g, activate)
}

export const corpReady = (g: Match) =>
  until(g, () => g.actingSeat === 'corp' && g.decisionState().choice.choose === 'action')

export const twoRemotes = { servers: ['remote1', 'remote2'].map(id => ({ id, root: ['pad_campaign'] })) }

export const pads = (g: Match) => g.servers.flatMap(s => s.root)
