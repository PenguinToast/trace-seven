"""E1352. Replay Summit's forced Konjin encounter without changing training evidence.

From the operator game directory run summit_case.py ATTEMPT --exe ACTOR
--sha256 PIN. The corrected continuation is diagnostic only. The accepted
game always uses the separately recorded TypeScript replacement.
"""
import argparse
from io import BytesIO
import json
from pathlib import Path
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_promotion as actor
import curve_replay
from dual_report import require
import repair_replay as prior
from span_window import _bind
import summit_results as summit


CASE = ('lane1/0180', 88, '.disputed.json', 660,
        '8ff67d69588aab484ee9c004fe0594d846d06fcf9f365bb4af3d8321c4daa334')
INDEX = 505
DIAGNOSTIC = dict(deal=88, steps=1530, passes=564, winner='corp',
                  digest='6c1cee1bfaaf17afce6b1defc8ecf9866ac4e337cc341baeb58cd66443791491')
ORACLE = r"""
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { auditor } from './bench/rust/audit.ts'
import { replay } from './bench/rust/policy_probe.ts'
const { work, original, moves, verdict, diagnostic } = JSON.parse(readFileSync(0,'utf8'))
const { deal } = verdict
for (const mode of ['audit', 'reference']) {
  const check = auditor(work, mode)
  assert.throws(() => check({deal, choices:original, complete:true}), err => err.step === 660)
  assert.deepEqual(check({deal, choices:moves, complete:true}), verdict)
}
for (const row of replay(work, Array(work.games).fill(moves), deal)) {
  if (diagnostic && row.step === 660) {
    assert.equal(row.choice, 4)
    assert.deepEqual(row.actions.map(a=>[a.id,a.dynamic]), [
      ['tunnel_vision','pump'], ['revolver','auto-pump-and-break'], ['revolver','pump'],
      ['shibboleth','pump'], [undefined,undefined]
    ])
  }
  console.log(JSON.stringify(row))
}
"""


def inputs(attempt):
    jobs, course, scripts = summit._inputs(attempt)
    job, = (j for j in jobs if j['name'] == 'summit-b')
    files, window, archive = actor.published_window.read(attempt, job)
    summit._review(files, window, job, course, scripts)
    case = _bind(prior.load, stride=summit)(job['name'], files, window, CASE)
    stem, deal, _, step, _ = CASE
    dispute = json.loads(files[stem+'.disputes.json'])[str(deal)]
    audit = json.loads(files[stem+'.audit.json'])
    require(dispute['referee'] == dict(deal=deal, mismatch=step)
            and dispute['digest'] == '02d52fd065cb3a02fbd0f007e21c4735594fb0b8f2f3fd8287b20bde00ca5551'
            and audit['disputed'] == audit['replayed'] == [deal]
            and case['original'][INDEX] == 6 and len(case['original']) == 966
            and case['checked']['digest'] == 'f34c9eab16da48879f37d18d3bd27b595f51386e0ba9dbfd874d3a671f881e79',
            'Unexpected Summit recovery')
    return case, archive


def check(exe, node, command, case, *, diagnostic):
    moves = case['choices']
    verdict = case['checked']
    if diagnostic:
        # Keep "Resolve remaining subroutines" after the two illegal
        # Tunnel Vision options disappear. All later indices are identical.
        moves = case['original'].copy()
        moves[INDEX] = 4
        verdict = DIAGNOSTIC
    payload = dict(work=case['work'], original=case['original'], moves=moves, verdict=verdict, diagnostic=diagnostic)
    tape = subprocess.run([node, '--input-type=module', '--eval', ORACLE], cwd=prior.ROOT,
                          input=json.dumps(payload).encode(), stdout=subprocess.PIPE, check=True).stdout
    expanded = prior.verify([exe], tape, verdict['steps'], True)
    # The policy stream bypasses forced continues, unlike the full trace.
    data = subprocess.run(command, input=struct.pack(f'<{len(moves)}I', *moves),
                          stdout=subprocess.PIPE, check=True).stdout
    stream, replies = BytesIO(data), BytesIO()
    counts = curve_replay.check_frames(stream, replies, [moves], [dict(verdict, deal=0)], 1)
    require(not stream.read(1), 'Extra replay data')
    if diagnostic:
        rejected = subprocess.run(command, input=struct.pack(f'<{INDEX+1}I', *case['original'][:INDEX+1]),
                                  capture_output=True)
        require(rejected.returncode == 1 and b'Invalid policy index' in rejected.stderr
                and rejected.stdout == prefix(data, INDEX+1), 'Expected rejection at the original index')
    return dict(verdict=verdict, expanded=expanded, bypass=counts)


def prefix(data, frames):
    start = 0
    for _ in range(frames):
        start += 16 + struct.unpack_from('<I', data, start+4)[0]
    return data[:start]


def main(args):
    exe = args.exe.resolve(strict=True)
    actor.pinned(exe, args.sha256)
    case, archive = inputs(args.attempt.resolve(strict=True))
    work, deal = case['work'], case['deal']
    with TemporaryDirectory() as tmp:
        workload, seeds = Path(tmp)/'work.json', Path(tmp)/'seeds.json'
        workload.write_text(json.dumps(dict(work, games=1, parallel=1, seed='frozen-replay', pairs=[work['pairs'][deal]])))
        seeds.write_text(json.dumps([work['seed']+'/'+str(deal)]))
        command = [exe, 'replay-policy', workload, seeds]
        result = {label: check(exe, args.node, command, case, diagnostic=label == 'diagnostic')
                  for label in ('diagnostic', 'accepted')}
    print(json.dumps(dict(actor=args.sha256, archive=archive, **result), allow_nan=False))


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--exe', type=Path, required=True)
    cli.add_argument('--sha256', required=True)
    cli.add_argument('--node', default='node')
    main(cli.parse_args())
