"""E1049. Run from operator game/ with python -IB test_host_index.py.

Synthetic board arrangements check host order and information boundaries.
Use host_index.py separately for actual games from the E991 archive.
"""
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
from host_index import build, runtime

PROBE = r"""
import assert from 'node:assert/strict'
import { pathToFileURL } from 'node:url'

const [base, trial] = process.argv.slice(2)
const load = (root, path) => import(pathToFileURL(root + '/' + path).href)
const { decks } = await load(base, 'catalog.ts')
const { Match } = await load(base, 'engine.ts')
const { compactBoard: original } = await load(base, 'bench/rust/audit_faces.ts')
const { compactBoard: indexed } = await load(trial, 'bench/rust/audit_faces.ts')
const game = new Match('host-index', decks['starter-corp'], decks['starter-runner'])
const first = game.makePiece('telework_contract', 'runner', 'installed')
const second = game.makePiece('telework_contract', 'runner', 'installed')
const child = game.makePiece('echelon', 'runner', 'installed')
const next = game.makePiece('unity', 'runner', 'installed')
for (const p of [first, second, child, next]) {
  p.faceup = true
  game.rig.push(p)
}
let views = 0
function compare() {
  const result = {}
  for (const seat of ['corp', 'runner']) {
    const control = original(game, seat)
    const candidate = indexed(game, seat)
    assert.deepEqual(candidate, control)
    result[seat] = candidate.rig
    views++
  }
  return result
}
assert.equal(compare().runner.length, 4)
// Reverse attachment time so sorting by insertion would put held pieces first.
const corp = game.makePiece('hedge_fund', 'corp', 'hosted')
const runner = game.makePiece('sure_gamble', 'runner', 'hosted')
corp.host = runner.host = first
game.corp.other.push(corp)
game.runner.other.push(runner)
child.host = next.host = first
const group = compare()
const ids = faces => faces.map(f => f.uid)
assert.deepEqual(ids(group.runner), [first.uid, second.uid])
for (const seat of ['corp', 'runner']) {
  const children = group[seat][0].hosted
  assert.deepEqual(ids(children), [child.uid, next.uid, runner.uid, corp.uid])
  assert.equal(children[2].id, seat === 'runner' ? runner.id : undefined)
  assert.equal(children[3].id, seat === 'corp' ? corp.id : undefined)
  assert.equal(group[seat][1].hosted, undefined)
}
// The nested host is installed. A held piece is never a traversal root.
next.host = child
const nested = compare().runner
assert.deepEqual(ids(nested[0].hosted[0].hosted), [next.uid])
child.host = second
child.counters.power = 2
const changed = compare().runner
assert.deepEqual(ids(changed[0].hosted), [runner.uid, corp.uid])
assert.deepEqual(ids(changed[1].hosted), [child.uid])
assert.equal(changed[1].hosted[0].counters.power, 2)
assert.deepEqual(ids(changed[1].hosted[0].hosted), [next.uid])
// Detaching the installed pieces and moving held pieces must clear old edges.
delete child.host
delete next.host
for (const p of [runner, corp]) {
  delete p.host
  p.zone = 'other'
}
assert.equal(compare().runner.length, 4)
assert.equal(views, 10)
console.log('Matched', views, 'hosted projections')
"""


def run():
    exe = runtime()
    with TemporaryDirectory() as tmp:
        folder = Path(tmp).resolve()
        arms = build(folder)
        script = folder/'probe.ts'
        script.write_bytes(PROBE.encode())
        subprocess.run([exe, '--no-env-file', '--no-install', script, *arms], check=True)


if __name__ == '__main__':
    run()
