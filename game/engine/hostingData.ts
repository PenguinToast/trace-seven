import type { Card } from '../catalog.ts'
import type { Definition } from './api.ts'

type Host = NonNullable<Definition['hosts']>
export type HostingRule = Omit<Host, 'accepts'> & { cards?: string[] }

// Evaluate printed-card predicates once. The browser and the server use
// the same choices without shipping the rules engine to the browser.
export function hostingData(cards: Record<string, Card>, definitions: Record<string, Definition>) {
  const hosts: Partial<Record<string, HostingRule>> = Object.create(null)
  const ice = { side: 'runner', installed: true, cards: [] as string[] } satisfies HostingRule
  const noHost: string[] = []
  const prints = Object.keys(definitions).map(id => cards[id])
  for (const [id, d] of Object.entries(definitions)) {
    if (d.noHost) noHost.push(id)
    if (d.hostIce) ice.cards.push(id)
    if (!d.hosts) continue
    const { accepts, ...rule } = d.hosts
    hosts[id] = accepts
      ? { ...rule, cards: prints.filter(c => c.side === rule.side && accepts(c, cards[id])).map(c => c.id) }
      : rule
  }
  for (const [id, { attachesTo }] of Object.entries(definitions)) {
    if (!attachesTo) continue
    for (const host of prints.filter(c => attachesTo(type => c.subtypes.includes(type)))) {
      const rule = hosts[host.id] ??= { side: cards[id].side, installed: true, cards: [] }
      // The puzzle editor supports one child zone per host. Retain storage
      // for cards with their own uninstalled contents; live installs are separate.
      if (!rule.installed && definitions[id].requiresRigHost) continue
      if (!rule.installed || rule.side !== cards[id].side)
        throw Error('Conflicting hosting rules for ' + host.id)
      rule.cards?.push(id)
    }
  }
  return { ice, noHost, hosts }
}
