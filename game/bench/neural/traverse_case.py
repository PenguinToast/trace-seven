"""E1378. Check the Traverse pass-order repair against both TypeScript oracles.

From operator game/ use traverse_case.py ATTEMPT --exe ACTOR --sha256 SHA.
Replay the accepted replacement as recorded. Also replay a disposable copy
of the rejected game with just the original Pichação intent restored.
Add --retries for both E1381 early stops, branches and replacements.
Add --late for the recovered Traverse A game and alternative jack-out.
"""
from argparse import ArgumentParser
from io import BytesIO
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import curve_replay
import repair_replay as prior
from span_window import _bind
import traverse_results as study


SPEC = ('lane0/0150', 174, '.disputed.json', 641,
        '77425972286f24e15f95709d67cc8f7f8280d80d29fd0be473862716a6970af0')
INTENT = dict(deal=174, steps=1315, passes=680, winner='corp',
              digest='a1f7bf6e6a3e996441ec7d5b6f7d5c0fc41b15b5730053ab65c41fae6d068d11')
INDEX = 228
ORACLE = r"""
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { auditor } from './bench/rust/audit.ts'
import { replay } from './bench/rust/policy_probe.ts'
const { work, original, choices, checked, deal, moves, intent } = JSON.parse(readFileSync(0,'utf8'))
for (const mode of ['audit', 'reference']) {
  const check = auditor(work, mode)
  assert.throws(() => check({deal, choices:original, complete:true}), e => e.step === 641)
  assert.deepEqual(check({deal, choices, complete:true}), checked)
  assert.deepEqual(check({deal, choices:moves, complete:true}), intent)
}
for (const tape of [choices, moves]) {
  const rows = [...replay(work, Array(work.games).fill(tape), deal)]
  if (tape === moves) {
    const event = rows.find(r => r.step === 597)
    assert.equal(event.choice, 0)
    assert.deepEqual(event.actions.map(a=>[a.trigger, a.id, a.card]), [
      ['passIce','pichacao','remote1.ice.0.hosted.0'], ['passIce','sipa','rig.1']
    ])
  }
  console.log(JSON.stringify(rows.map(r => JSON.stringify(r)).join('\n')+'\n'))
}
"""


RETRIES = (
    ('lane0/0012', 378, '.provisional.json', 1017,
     '2cc3bba9c29f1d7ec09b7980f069619fe97eda0ab303f2f941941154b8fe26f9'),
    ('lane0/0172', 242, '.provisional.json', 833,
     '3b86a7a4381b7abb07c7e69233c485334d669927841d9debe6031121660ddafc'),
)
EXTEND = 12
# Use the very next menu after the old actor stopped. Exercise both
# remotes or the two outcomes of Boto's optional trash, then pick index
# zero through the continuation. These lines have no training status.
RETRY_ORACLE = prior.ORACLE + r"""
const extend = """ + str(EXTEND) + r"""
const moves = [...original, ...Array(extend).fill(0)]
const branch = () => [...replay(work, Array(work.games).fill(moves), deal, steps + extend)]
const first = branch()
const pick = first.find(row => row.step === steps)
assert.equal(pick.side, 'corp')
assert.equal(pick.choice, 0)
if (deal === 378) {
  assert.deepEqual(pick.actions.map(a=>[a.mode, a.pickPurpose]), [
    ['remote2','targetServer'], ['remote3','targetServer']
  ])
} else {
  assert.equal(pick.actions[0].pickPurpose, 'trash')
  assert.equal(pick.actions.at(-1).mode, 'decline')
}
moves[original.length] = pick.actions.length-1
for (const rows of [first, branch()]) {
  console.log(JSON.stringify(rows.map(row => JSON.stringify(row)).join('\n')+'\n'))
}
"""


def inputs(attempt):
    jobs, course, scripts = study._inputs(attempt)
    job, = (j for j in jobs if j['name'] == 'traverse-b')
    files, window, archive = prior.actor.published_window.read(attempt, job)
    study._review(files, window, job, course, scripts)
    case = _bind(prior.load, stride=study)(job['name'], files, window, SPEC)
    stem, deal, _, step, _ = SPEC
    dispute = json.loads(files[stem+'.disputes.json'])[str(deal)]
    audit = json.loads(files[stem+'.audit.json'])
    require(dispute['referee'] == dict(deal=deal, mismatch=step)
            and dispute['digest'] == 'f4df1992dc55343d92e5d54643cdd38dc3e2e676b046b34dc67ba96499b384a4'
            and audit['disputed'] == audit['replayed'] == [deal]
            and case['original'][INDEX] == 1 and len(case['original']) == 635
            and case['checked']['digest'] == '6cca021cec3ab1ff5a0daaf2a333eb1b2ea8c16a307971c7c06722c2757733cf',
            'Unexpected Traverse repair')
    return case, archive, (job, files, window)


def actor_command(exe, *args):
    if os.name != 'nt' or exe.suffix.lower() == '.exe':
        return [exe, *args]

    # Run the same static binary used for deployment. Pass workload and
    # seed files directly through their local drive mounts, without a shell.
    def mounted(path):
        path = path.resolve(strict=True)
        require(path.drive and len(path.drive) == 2 and path.drive[1] == ':', 'Expected mounted drive')
        return '/mnt/'+path.drive[0].lower()+path.as_posix()[2:]

    return ['wsl.exe', '--distribution', 'Ubuntu-24.04', '--exec', '/usr/bin/nice', '-n', '19',
            '/usr/bin/env', 'CUDA_VISIBLE_DEVICES=-1', mounted(exe),
            *(mounted(arg) if isinstance(arg, Path) else arg for arg in args)]


def compare(exe, command, choices, verdict, tape):
    expanded = prior.verify(actor_command(exe), json.loads(tape).encode(), verdict['steps'], True)
    data = subprocess.run(command, input=struct.pack(f'<{len(choices)}I', *choices),
                          stdout=subprocess.PIPE, check=True).stdout
    stream = BytesIO(data)
    compact = curve_replay.check_frames(stream, BytesIO(), [choices], [dict(verdict, deal=0)], 1)
    require(not stream.read(1), 'Extra replay data')
    return dict(verdict=verdict, expanded=expanded, compact=compact)


def check_game(exe, case, accepted, other=None):
    work, deal = case['work'], case['deal']
    with TemporaryDirectory() as tmp:
        workload, seeds = Path(tmp)/'work.json', Path(tmp)/'seeds.json'
        workload.write_text(json.dumps(dict(work, games=1, parallel=1, seed='frozen-replay',
                                            pairs=[work['pairs'][deal]])))
        seeds.write_text(json.dumps([work['seed']+'/'+str(deal)]))
        command = actor_command(exe, 'replay-policy', workload, seeds)
        result = dict(accepted=compare(exe, command, case['choices'], case['checked'], accepted))
        if other is not None:
            moves, corrected = other
            result['diagnostic'] = compare(exe, command, moves, INTENT, corrected)
        return result


def retry_paths(exe, node, publication):
    job, files, window = publication
    results = {}
    for spec in RETRIES:
        stem, deal, _, steps, _ = spec
        audit = json.loads(files[stem+'.audit.json'])
        require(audit['replayed'] == [deal] and not audit['disputed'], 'Different retry')
        case = _bind(prior.load, stride=study)(job['name'], files, window, spec)
        raw = subprocess.run([node, '--input-type=module', '--eval', RETRY_ORACLE], cwd=prior.ROOT,
                             input=json.dumps(case).encode(), stdout=subprocess.PIPE, check=True).stdout
        original, accepted, first, last = raw.splitlines()
        row = check_game(exe, case, accepted)
        row['prefix'] = prior.verify(actor_command(exe), json.loads(original).encode(), steps, False)
        row['extended'] = [prior.verify(actor_command(exe), json.loads(t).encode(), steps+EXTEND, False)
                           for t in (first, last)]
        results[stem] = row
    return results


LATE = ('lane1/0218', 88, '.provisional.json', 680,
        '31af8dc71b67a25bc02783ca7a00190ad3ff89fe8eba5f4c17c6fb939464e09d')
# The provisional 680-step prefix ends well before the forced encounter
# on the accepted tape. Preserve both histories and test both answers.
LATE_ORACLE = prior.ORACLE + r"""
const emit = (moves, limit) => {
  const rows = [...replay(work, Array(work.games).fill(moves), deal, limit)]
  console.log(JSON.stringify(rows.map(r => JSON.stringify(r)).join('\n')+'\n'))
  return rows
}
emit([...original, ...Array(12).fill(0)], 692)
const counter = [...choices.slice(0,601), 1, 1, 1, 1, 0, 1, 1, 1, 1, 3]
const rows = emit(counter,838)
const pick = step => {
  const r = rows.find(r => r.step === step)
  return r.actions[r.choice]
}
assert.equal(pick(820).id,'anemone')
assert.equal(pick(822).id,'project_yagi_uda')
assert.equal(pick(823).id,'anemone')
assert.equal(pick(824).id,'flyswatter')
assert.equal(pick(825).pickPurpose,'jackOut')
assert.equal(pick(825).answer,false)
assert.equal(choices[601],0)
for (let i=826; i<838; ++i) assert.equal(pick(i).kind,'continue')
"""


def late_case(attempt, exe, node):
    jobs, course, scripts = study._inputs(attempt)
    job, = (j for j in jobs if j['name'] == 'traverse-a')
    files, window, archive = prior.actor.published_window.read(attempt, job)
    study._review(files, window, job, course, scripts)
    stem, deal = LATE[:2]
    audit = json.loads(files[stem+'.audit.json'])
    require(window['terminal'] and audit['replayed'] == [deal] and not audit['disputed'], 'Changed late recovery')
    case = _bind(prior.load, stride=study)(job['name'], files, window, LATE)
    return late_paths(exe, node, case, archive)


def late_paths(exe, node, case, archive):
    data = subprocess.check_output([node, '--input-type=module', '--eval', LATE_ORACLE],
                                   cwd=prior.ROOT, input=json.dumps(case).encode())
    original, accepted, early, decline = data.splitlines()
    return dict(archive=archive, **check_game(exe, case, accepted),
                prefix=prior.verify(actor_command(exe), json.loads(original).encode(), case['steps'], False),
                extended=prior.verify(actor_command(exe), json.loads(early).encode(), 692, False),
                decline=prior.verify(actor_command(exe), json.loads(decline).encode(), 838, False))


def run(attempt, exe, sha256, node='node', retries=False, late=False):
    exe = exe.resolve(strict=True)
    prior.actor.pinned(exe, sha256)
    case, archive, publication = inputs(attempt.resolve(strict=True))
    moves = case['original'].copy()
    moves[INDEX] = 0
    payload = dict(case, moves=moves, intent=INTENT)
    raw = subprocess.run([node, '--input-type=module', '--eval', ORACLE], cwd=prior.ROOT,
                         input=json.dumps(payload).encode(), stdout=subprocess.PIPE, check=True).stdout
    accepted, corrected = raw.splitlines()
    result = check_game(exe, case, accepted, (moves, corrected))
    if retries:
        result['retries'] = retry_paths(exe, node, publication)
    if late:
        del publication
        result['late'] = late_case(attempt.resolve(strict=True), exe, node)
    prior.actor.pinned(exe, sha256)
    return dict(archive=archive, actor=sha256, **result)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--exe', type=Path, required=True)
    cli.add_argument('--sha256', required=True)
    cli.add_argument('--node', default='node')
    cli.add_argument('--retries', action='store_true')
    cli.add_argument('--late', action='store_true')
    print(json.dumps(run(**vars(cli.parse_args())), allow_nan=False))
