import type { Card } from '../../catalog.ts'
import { Modal } from '../shared.tsx'
import { factionName, prettify } from './cards.tsx'

export const emptyFilters = { type: '', faction: '', subtype: '', set: '', cost: '', owned: false, all: false }
export type Filters = typeof emptyFilters
export function fits(c: Card, f: Filters) {
  return (!f.type || c.type === f.type) &&
    (!f.faction || c.faction === f.faction) &&
    (!f.subtype || c.subtypes.includes(f.subtype)) &&
    (!f.set || c.set === f.set) &&
    (!f.cost || c.cost !== null && c.cost <= Number(f.cost))
}

export function filterChips(f: Filters): [keyof Filters, string][] {
  const chips: [keyof Filters, string][] = []
  if (f.all) chips.push(['all', 'Entire catalog'])
  if (f.owned) chips.push(['owned', 'In deck'])
  if (f.faction) chips.push(['faction', factionName(f.faction)])
  if (f.subtype) chips.push(['subtype', prettify(f.subtype)])
  if (f.set) chips.push(['set', prettify(f.set)])
  if (f.cost) chips.push(['cost', 'Cost ≤ ' + f.cost])
  return chips
}

function Options({ values, label, current, name = prettify, set }: {
  values: string[]; label: string; current: string; name?: (id: string) => string; set: (value: string) => void
}) {
  return <label>{label}
    <select value={current} onChange={e => set(e.target.value)}>
      <option value="">Any</option>
      {[...new Set([...values, current])].filter(Boolean).sort().map(id =>
        <option key={id} value={id}>{name(id)}</option>
      )}
    </select>
  </label>
}

export function FilterDialog({ scope, f, change, count, close }: {
  scope: Card[]; f: Filters; change: (value: Filters) => void; count: number; close: () => void
}) {
  return <Modal label="Card filters" close={close}>
    <h2>Card filters</h2>
    <div className="ws-filter-grid">
      <Options label="Faction" values={scope.map(c => c.faction)}
        name={id => id.startsWith('neutral') && f.all ? prettify(id) : factionName(id)}
        current={f.faction} set={faction => change({ ...f, faction })} />
      <Options label="Subtype" values={scope.flatMap(c => c.subtypes)}
        current={f.subtype} set={subtype => change({ ...f, subtype })} />
      <Options label="Set" values={scope.map(c => c.set)}
        current={f.set} set={set => change({ ...f, set })} />
      <label>Maximum cost
        <input type="number" min="0" placeholder="Any" value={f.cost}
          onChange={e => change({ ...f, cost: e.target.value })} />
      </label>
    </div>
    <label><input type="checkbox" checked={f.owned} onChange={e => change({ ...f, owned: e.target.checked })} />Only cards in my deck</label>
    <label><input type="checkbox" checked={f.all} onChange={e => change({ ...f, all: e.target.checked })} />Entire catalog, including both sides and banned cards</label>
    <div className="row">
      <button onClick={() => change(emptyFilters)}>Clear filters</button>
      <button className="primary" onClick={close}>Show {count} {count === 1 ? 'card' : 'cards'}</button>
    </div>
  </Modal>
}

export function SearchHelp({ runner, example, close }: { runner: boolean; example: (s: string) => void; close: () => void }) {
  const examples = runner
    ? ['criminal decoder', 'event "gain 9 credits"', 'icebreaker cost<=3']
    : ['nbn tag', 'barrier cost<=3', 'agenda points=2']
  return <Modal label="Search help" close={close}>
    <h2>Find a card</h2>
    <p>Combine words from a card’s name, rules, faction, type, subtype or set. Use quotes to keep words together. Try one of these searches.</p>
    <div className="list">{examples.map(q => <button key={q} onClick={() => { example(q); close() }}>{q}</button>)}</div>
    <p>Compare printed cost, strength, influence, points, advancement, trash or MU with <code>= &lt; &gt; &lt;= &gt;=</code>.</p>
    <p>Search by name to see why a card can’t go in your deck. Use Filters to browse both sides and all formats.</p>
    <p>Press <kbd>/</kbd> to search, <kbd>Enter</kbd> to inspect the top result or <kbd>Esc</kbd> to clear.</p>
  </Modal>
}
