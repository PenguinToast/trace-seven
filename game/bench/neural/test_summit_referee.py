"""E1290. With --audit compare both live verifier modes with the frozen reference.

The disposable driver uses legal random moves. No trained weights or scoring
opponents are needed. Run from operator game/ with Bun 1.4.4 on PATH.
"""
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from test_verified_referee import unpack
from verified_referee import BASE, read, digest, require
import summit_registration as field
import summit_referee as referee
import sweep_gate


DRIVER = r"""
import { readFileSync } from 'node:fs'
import { Match } from './engine.ts'
import { auditor } from './bench/rust/audit.ts'
import { forcedPasses } from './bench/rust/tensor.ts'
const timing = { corp: { manualWindows: true }, runner: { manualWindows: true } }
let state = 1290
for (const path of process.argv.slice(2)) {
  const spec = JSON.parse(readFileSync(path, 'utf8'))
  const check = auditor(spec, 'reference')
  for (const deal of [0, 161, 430, 431]) {
    const [corp, runner] = spec.pairs[deal]
    const game = new Match(spec.seed + '/' + deal, corp, runner, undefined, undefined, false,
      corp.format === runner.format ? corp.format : undefined, timing, 'headless')
    const choices = []
    let steps = 0
    while (!game.winner) {
      const side = game.actingSeat, v = game.project(side)
      state = (Math.imul(1664525, state) + 1013904223) >>> 0
      const choice = Math.floor(state * v.actions.length / 4294967296)
      choices.push(choice)
      game.apply(side, v.actions[choice].key)
      steps++
      steps += forcedPasses(game, steps).passes
    }
    const request = { deal, choices, complete: true }
    const result = check(request)
    if (result.winner !== game.winner || result.steps !== steps) throw Error('Divergent reference')
    console.log(JSON.stringify({ request, result }))
  }
}
"""


def workloads(folder):
    doc = json.loads(field.table(generate=True))
    decks = doc['decks']
    flags = dict.fromkeys(['forced_passes','live_ice','subroutines','captions',
                           'run_history','access_links','current_links'], True)
    for i in (0, 1, 16, 32, 48, 64, 239):
        pairs = [[decks[c],decks[r]] for c,r in doc['registrations'][i]]
        for label in field.WORKLOADS:
            path = folder/f'{label}-{i}.json'
            raw = json.dumps(dict(seed=f'{label}/{i}/0', games=432, parallel=128, pairs=pairs,
                                  **flags), separators=(',',':')).encode()
            path.write_bytes(raw)
            slot = list(field.SEEDS).index(label[:-2])
            yield path, digest(raw), sweep_gate.compact(slot, i)


def audit():
    require(subprocess.check_output(['bun','--version']).strip() == b'1.4.4', 'Unexpected runtime')
    with TemporaryDirectory() as tmp:
        folder = Path(tmp).resolve()/'overlay'
        old = unpack(Path('.neural/cloud-relay-e859').resolve(), folder)
        final = referee.stage(folder, old)
        require({k for k in old if final[k] != old[k]} == {referee.NATIVE}, 'Changed production files')
        referee.verify({k:digest(read(folder/k)) for k in final if (folder/k).is_file()})
        driver = folder/BASE/'summit_trial.ts'
        driver.write_text(DRIVER, encoding='utf8')
        workloads_in_order = list(workloads(folder))
        bun = ['bun','--no-env-file','--no-install']
        stream = subprocess.check_output([*bun,driver,*(w[0] for w in workloads_in_order)])
        records = iter(json.loads(row) for row in stream.splitlines())
        requests, expected, games = [], [], []
        for j,(path, pin, compact) in enumerate(workloads_in_order,1):
            requests.append(dict(open=j,workload=str(path)))
            expected.append(dict(opened=j,direct=True,compact=compact,schedule=pin))
            for deal in (0,161,430,431):
                item = next(records)
                require(item['request']['deal'] == item['result']['deal'] == deal, 'Wrong deal')
                requests.append(item['request'])
                expected.append(item['result'])
                games.append(item['result'])
            requests.extend([dict(deal=0,choices=[999999],complete=True),dict(seal=j)])
            expected.extend([dict(deal=0,mismatch=0),dict(sealed=j,direct=True,compact=compact,checked=5)])
        require(next(records,None) is None, 'Extra reference')
        wire = ''.join(json.dumps(row)+'\n' for row in requests).encode()
        worker = folder/referee.PRIVATE/referee.AUDIT
        received = subprocess.check_output([*bun,worker,'--persistent','--report-mismatch'],input=wire)
        actual = [json.loads(raw) for raw in received.splitlines()]
        require(len(actual) == len(expected), f'Wrong receipt count {len(actual)} vs {len(expected)}')
        differences = [(i,x,y) for i,(x,y) in enumerate(zip(actual, expected, strict=True)) if x != y]
        require(not differences, f'Changed {len(differences)} referee receipts. First two {differences[:2]}')
        return dict(games=len(games), steps=sum(r['steps'] for r in games), passes=sum(r['passes'] for r in games),
                    compact_opens=sum(w[2] for w in workloads_in_order), opens=len(workloads_in_order),
                    receipts=digest(received))


class Referee(unittest.TestCase):
    def test_admission_fails_on_foreign_worker_or_private_tree(self):
        pins = {referee.NATIVE:referee.SCRIPTS['native_audit.py'],referee.PRIVATE+referee.AUDIT:'a'*64}
        with patch.object(referee,'reference'), patch.object(referee,'CANDIDATE',
                referee.identity({referee.AUDIT:'a'*64})):
            referee.verify(pins)
            for key in (*pins, referee.PRIVATE+'extra'):
                with self.assertRaisesRegex(ValueError, 'Unexpected verifier'):
                    referee.verify(pins | {key:'b'*64})


if __name__ == '__main__':
    if sys.argv[1:] == ['--audit']:
        print(json.dumps(audit()))
    else:
        unittest.main()
