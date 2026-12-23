// Piles of identical prints can leave the same public totals and card names
// for different payments, hosts or targets. Name those copies by their
// checkpoint handles, before any move into or out of a hidden zone.
import assert from 'node:assert/strict'

const piles = new Map([
  ['corp.discard', [416, 1182, 1347, 1395, 1436]],
  ['corp.hand', [1182, 1395, 1416, 1523]],
  ['corp.scored', [1523]],
  ['runner.hand', [426, 1401, 1439, 1549]],
  ['runner.scored', [1132]],
  ['runner.discard', [17, 364, 426, 1016, 1428, 1439, 1507, 1549]],
  ['rig', [17, 364, 1016, 1428, 1507]],
])

export function physical(index, g, inventory) {
  const key = (p) => {
    assert.ok(inventory.has(p), 'missing checkpoint identity')
    return inventory.get(p)
  }
  const facts = {}
  for (const [name, ids] of piles) {
    if (!ids.includes(index)) continue
    const [seat, pile] = name.split('.')
    facts[name] = (pile ? g[seat][pile] : g.rig).map(key)
  }
  if (index === 70) {
    const ice = g.servers.flatMap((s) => s.ice)
    const marks = g.rig.flatMap((source) =>
      ice.filter((target) => source.marks[target.uid] === 1).map((target) => [key(source), key(target)]),
    )
    assert.equal(marks.length, 1)
    facts.marked = marks
  }
  if (index === 1143) {
    const { choice, selection } = g.decisionState()
    assert.equal(choice.choose, 'access')
    facts.penalty = key(selection.t)
  }
  if (index === 416 || index === 1436) facts.rd = g.corp.deck.slice(0, 3).map(key)
  if ([663, 1409, 1418].includes(index)) {
    facts.hosts = Object.fromEntries(
      [...inventory.keys()].filter((p) => p.host).map((p) => [key(p), key(p.host)]),
    )
  }
  if ([472, 1225, 1409, 1416].includes(index)) {
    // Assert both seat views independently. A player who installed a card in
    // a remote knows the print even when the other seat sees only its back.
    const zone = index === 1225 ? 'ice' : 'root'
    const boards = ['corp', 'runner'].map((side) => g.project(side, false, false))
    facts.servers = g.servers.flatMap((s) =>
      s[zone].map((p, slot) => [
        s.id,
        zone,
        slot,
        key(p),
        !!p.faceup,
        !!p.marks.runnerSeen,
        ...boards.map((b) => {
          const { id, seenId } = b.servers.find((t) => t.id === s.id)[zone][slot]
          return [id ?? null, seenId ?? null]
        }),
      ]),
    )
  }
  if (Object.keys(facts).length) return facts
}
