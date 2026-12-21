"""E1049. Compare E1028 with a fresh per-projection host index.

From the operator game/ run host_index.py E991_ATTEMPT 101 --games 32.
Omit --games for every game on all four lanes. Each new process uses both
private trees in one Bun runtime and never changes a course or marker.
"""
import argparse
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
from credit_compact import accepted, candidate, prior, ref, relay
from verified_referee import digest, read, replace, require

FACES = 'bench/rust/audit_faces.ts'
WINDOWS_BUN = 'cb1d8e6564e655e49d30cead359750a1cbbd12f42651caa4b62244d7bd93c244'

# Same piece identity and ordering as Match.hosted. Discard the index after
# every projection, including consecutive views by the same seat.
INDEX = b"""  let hosts: Map<Piece, Piece[]> | undefined
  for (const zone of [g.rig, g.runner.other, g.corp.other]) {
    for (const p of zone) {
      if (!p.host) continue
      const siblings = hosts?.get(p.host)
      if (siblings) siblings.push(p)
      else (hosts ??= new Map()).set(p.host, [p])
    }
  }
"""


def runtime():
    linux = sys.platform == 'linux'
    path = Path('.neural/cloud-a/bun' if linux else
                '.neural/runtime/node_modules/@oven/bun-windows-x64/bin/bun.exe').absolute()
    require(digest(path.read_bytes()) == (relay.RUNTIME if linux else WINDOWS_BUN)
            and subprocess.check_output([path, '--version']).strip() == b'1.4.4', 'Changed Bun')
    return path


def build(folder):
    folder = folder/'overlay'
    folder.mkdir()
    files = prior.stage(folder, relay.unpack(Path('.neural/cloud-relay-e859').absolute(), folder))
    control = folder/'compact'
    require(candidate(folder, files) == control/ref.AUDIT, 'Unexpected E1028 tree')
    base = {p.relative_to(control).as_posix(): read(p) for p in control.rglob('*') if p.is_file()}
    require(b'return [...this.rig, ...this.runner.other, ...this.corp.other].filter((p) => p.host === host)'
            in base['engine/match.ts'], 'Changed hosted card order')
    code = replace(base[FACES], b'  const r = g.run', INDEX+b'  const r = g.run')
    code = replace(code, b'const children = g.hosted(p)\n      if (children.length)',
                   b'const children = hosts?.get(p)\n      if (children)')
    trial = folder/'indexed'
    for key, data in (base | {FACES: code}).items():
        path = trial/key
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open('xb') as f:
            f.write(data)
        read(path, digest(data))
    print(json.dumps(dict(original=digest(base[FACES]), indexed=digest(code))), flush=True)
    return control, trial


# Hold original deal numbers and all registrations fixed even on a sampled run.
# Check every winner, step, forced pass count and ordered input/action digest.
BENCH = r"""
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { pathToFileURL } from 'node:url'

const libraries = []
for (const path of process.argv.slice(2)) {
  const { auditor } = await import(pathToFileURL(path + '/bench/rust/audit.ts').href)
  const { auditLabels } = await import(pathToFileURL(path + '/engine/messages.ts').href)
  auditLabels.render = false
  libraries.push(auditor)
}
assert.equal(libraries.length, 2)
const { games, tapes } = JSON.parse(readFileSync(0, 'utf8'))
const totals = [0, 0], cpu = [0, 0]
let steps = 0, passes = 0, pairs = 0, faster = 0
for (const [i, { work, choices, checked, marker }] of tapes.entries()) {
  assert.equal(work.games, 432)
  const check = libraries.map(fn => fn(work))
  const wall = [0, 0]
  const deals = Array.from({length: games}, (_, j) => (j * 137 + 29 * i) % 432)
  assert.equal(new Set(deals).size, games)
  const play = (arm, deal) => check[arm]({ deal, choices: choices[deal], complete: true })
  for (let warm = 0; warm < (i ? 2 : 8); warm++) {
    for (const arm of [0, 1]) assert.deepEqual(play(arm, 431-warm), checked[431-warm])
  }
  for (let start = 0; start < games; start += 4) {
    const group = deals.slice(start, start + 4)
    const first = +[1, 2].includes((start/4 + i) % 4)
    const seconds = [0, 0]
    for (const k of [first, 1-first]) {
      const before = process.cpuUsage()
      const begin = performance.now()
      const verdicts = group.map(deal => play(k, deal))
      seconds[k] = (performance.now() - begin) / 1000
      const used = process.cpuUsage(before)
      cpu[k] += (used.user + used.system) / 1e6
      wall[k] += seconds[k]
      totals[k] += seconds[k]
      for (const [j, deal] of group.entries()) assert.deepEqual(verdicts[j], checked[deal])
    }
    pairs++
    faster += +(seconds[1] < seconds[0])
    for (const deal of group) {
      steps += checked[deal].steps
      passes += checked[deal].passes
    }
  }
  console.log(JSON.stringify({ marker, games, wall }))
}
console.log(JSON.stringify({ games: tapes.length*games, steps, passes, pairs, faster, wall: totals, cpu }))
"""


def run(attempt, indices, games):
    require(4 <= games <= 432 and games % 4 == 0, 'Use complete groups of four')
    exe = runtime()
    tapes = [dict(work=json.loads(data), choices=choices, checked=checked, marker=proof['marker'])
             for proof, data, choices, checked in accepted(attempt, indices)]
    with TemporaryDirectory() as tmp:
        folder = Path(tmp).resolve()
        arms = build(folder)
        path = folder/'measure.ts'
        path.write_bytes(BENCH.encode())
        subprocess.run([exe, '--no-env-file', '--no-install', path, *arms], check=True,
                       input=json.dumps(dict(games=games, tapes=tapes)).encode())


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('rounds', type=int, nargs='+')
    cli.add_argument('--games', type=int, default=432)
    args = cli.parse_args()
    run(args.attempt.absolute(), args.rounds, args.games)
