"""E983. Check both seed guards and compare private replay with the original E859 oracle.

From operator game/ use python -IB PATH/test_tempo_referee.py --bun PATH/TO/bun
for the isolated full rehearsal. Uses the E978 rotation and no checkpoints.
"""
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import tempo_referee as ref
from verified_referee import AUDIT, BASE, NATIVE, PRIVATE, digest, identity, read, require


INVALID = ('tempo-a-1/0/0', 'tempo-b-0/40/0', 'tempo-c-0/3/0', 'tempo-a-0/00/0',
           'tempo-a-0/2/1', 'tempo-b-0/0/0\n', 'credit-b-0/3/0')


class Admission(unittest.TestCase):
    def test_reference_and_private_worker_are_pinned_independently(self):
        import verified_referee
        manifest = {BASE+AUDIT: 'original', PRIVATE+AUDIT: 'direct', NATIVE: ref.SCRIPTS['native_audit.py']}
        with (patch.object(verified_referee, 'SOURCE', identity({AUDIT: 'original'})),
              patch.object(ref, 'CANDIDATE', identity({AUDIT: 'direct'}))):
            ref.verify(manifest)
            for key in (*manifest, PRIVATE+'extra.ts'):
                with self.assertRaises(ValueError):
                    ref.verify(manifest | {key: 'changed'})

    def test_wrong_or_multiple_seed_hooks_fail_closed(self):
        for raw in (b'other >= 240', b'(?:relay|stride|credit)-([ab])-[01]/(0|[1-9][0-9]{0,2})/0' * 2):
            with self.assertRaisesRegex(ValueError, 'Changed verifier hook'):
                ref._restrict(raw, typescript=False)


# Generate independent choices from the original legal menu, bypassing
# only forced Continue. Recheck every transcript in the full reference.
REFERENCE = """
import { readFileSync } from 'node:fs'
import { Match } from './engine.ts'
import { auditor } from './bench/rust/audit.ts'
import { forcedPasses, POLICY_LIMIT } from './bench/rust/tensor.ts'
const spec = JSON.parse(readFileSync(0, 'utf8'))
const [corp, runner] = spec.pairs[0]
const manual = { manualWindows: true }
const game = new Match(spec.seed + '/0', corp, runner, undefined, undefined, false,
    corp.format === runner.format ? corp.format : undefined, { corp: manual, runner: manual }, 'headless')
const choices = []
let steps = 0, state = 983
while (!game.winner && steps < POLICY_LIMIT) {
  const seat = game.actingSeat
  const actions = game.project(seat).actions
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0
  const pick = state % actions.length
  choices.push(pick)
  game.apply(seat, actions[pick].key)
  steps++
  steps += forcedPasses(game, steps).passes
}
const row = auditor(spec, 'reference')({ deal: 0, choices, complete: true })
console.log(JSON.stringify({ choices, row }))
"""


def rehearse(bun):
    from tempo_registration import table
    from test_verified_referee import unpack
    require('native_audit' not in sys.modules and 'collect' not in sys.modules, 'Use an isolated interpreter')
    require(subprocess.check_output([bun, '--version']).strip() == b'1.4.4', 'Wrong Bun version')
    data = json.loads(table())
    test = unittest.TestCase()
    with TemporaryDirectory() as tmp:
        folder = Path(tmp).resolve()/'overlay'
        original = unpack(Path('.neural/cloud-relay-e859'), folder)
        files = ref.stage(folder, original)
        ref.verify({k: digest(read(folder/k, sha)) for k, sha in files.items() if (folder/k).is_file()})
        sys.path.insert(0, str((folder/NATIVE).parent))
        import native_audit as audit
        require(Path(audit.__file__) == folder/NATIVE, 'Wrong audit client')
        path = folder/'spec.json'
        for job in ('a', 'b'):
            for i in range(40):
                test.assertIs(audit.projection(f'tempo-{job}-0/{i}/0'), True)
        ctor = audit.StreamAudit
        with patch.object(audit, 'StreamAudit', lambda *a, **kw: ctor(*a, **kw)), audit.AuditWorkers() as pool:
            for job, index in (('a', 0), ('b', 39)):
                pair = [data['decks'][n] for n in data['registrations'][index][0]]
                spec = dict(seed=f'tempo-{job}-0/{index}/0', games=1, pairs=[pair], forced_passes=True,
                            live_ice=True, subroutines=True, captions=True, run_history=True,
                            access_links=True, current_links=True)
                path.write_bytes(json.dumps(spec).encode())
                cmd = [bun, '--no-env-file', '--no-install', '--eval', REFERENCE]
                record = json.loads(subprocess.check_output(cmd, cwd=folder/BASE, input=path.read_bytes()))
                row, clean = record['row'], record['choices']
                result = dict(i=0, winner=row['winner'], steps=row['steps'], forced_passes=row['passes'])
                test.assertEqual(audit._schedule(path, bun, 1)[3][-2], folder/BASE/AUDIT)
                for corrupt in (False, True):
                    choices = [[999999] if corrupt else clean]
                    repairs = []

                    def repair(disputed):
                        repairs.append(disputed)
                        choices[0] = clean

                    with audit.StreamAudit(path, bun, 1, session=pool, report_mismatch=True) as trial:
                        test.assertIs(trial.direct, True)
                        test.assertEqual(trial.command[-3], folder/PRIVATE/AUDIT)
                        trial.submit(0, choices[0])
                        verdict = trial.finish([result], choices, [row['digest']], repair=repair)
                        test.assertEqual(verdict, [row])
                        test.assertEqual(repairs, [{0: dict(deal=0, mismatch=0)}] if corrupt else [])
                print(spec['seed'], json.dumps(row), flush=True)
        for seed in INVALID:
            with test.assertRaises(ValueError):
                audit.projection(seed)
            path.write_bytes(json.dumps(dict(spec, seed=seed)).encode())
            request = json.dumps(dict(open=1, workload=str(path))).encode()+b'\n'
            proc = subprocess.run([bun, '--no-env-file', '--no-install', folder/PRIVATE/AUDIT, '--persistent'],
                                  input=request, capture_output=True, timeout=15)
            test.assertNotEqual(proc.returncode, 0)
            test.assertFalse(proc.stdout)
            test.assertIn(b'Invalid verifier workload', proc.stderr)
        print('Verified both endpoints, original recovery and', len(INVALID), 'rejected seeds in both guards')


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[1] == '--bun':
        rehearse(str(Path(sys.argv[2]).resolve(strict=True)))
    else:
        unittest.main()
