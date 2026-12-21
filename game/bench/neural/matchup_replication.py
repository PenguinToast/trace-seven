"""E1134. Preregister the E1133 ranking signal on the remaining E1100 schedule.

Run --protocol without touching the training archives. Record the protocol
digest externally. Only after both terminal receipts exist, run --score DIGEST
with that original digest, never a fresh one computed at scoring time.

This is a temporal replication on continuing learners with shared ancestry.
The identities are held out within each regression fold, not from the policies
or the previous screen. The intervals condition on fitted scores and schedule.
A positive result cannot establish an effect on strength or on learning.
"""
import argparse
import json
from pathlib import Path
import sys
import tarfile

import numpy as np
import scipy

sys.path.insert(0, str(Path(__file__).resolve().parent))
import matchup_interaction as frozen
from matchup_interaction import check, digest, published_window, sweep

E1133 = '5e074829c0065b9fab985a4289b48f2ccfff923f900086b5f8de4886329b2485'
START, CUT, STOP = 120, 180, 240
DIRECTIONS = ('A_to_B', 'B_to_A')
FORMATS = ('standard', 'open')
MIN_ESS = 500


def source_hash(module):
    return digest(Path(module.__file__).read_bytes().replace(b'\r\n', b'\n'))


def protocol():
    """Content-address the evaluator, the frozen procedure and the input contract."""
    check(source_hash(frozen) == E1133 and (frozen.MID, sweep.MID, sweep.ROUNDS) == (120, 120, 240),
          'Changed E1133 procedure or E1100 schedule')
    plan = sweep.plan
    spec = dict(
        study='E1134', e1133=E1133, evaluator=source_hash(sys.modules[__name__]),
        reader=source_hash(published_window), verifier=source_hash(sweep),
        numpy=np.__version__, scipy=scipy.__version__,
        attempt=frozen.ATTEMPT, root=plan.TARGET.name, plan=plan.PLAN, launch=plan.LAUNCH,
        table=plan.registration.TABLE, registrations=plan.REGISTRATIONS, workloads=sweep.WORKLOADS,
        seeds=sweep.SEEDS, midpoint=frozen.PINS, required_terminal_markers=2*STOP,
        fit_inclusive=[START, CUT-1], score_inclusive=[CUT, STOP-1], ordinary=frozen.ORDINARY,
        directions=DIRECTIONS, formats=FORMATS, pooled_lanes='equal within source and target job',
        design='continued E1100, shared ancestry, both identities excluded within each fit',
        primary='difficult minus easy Runner loss probability at balanced E1133 weights',
        success='pooled 95% lower bound > 0, each direction and each direction by format > 0',
        minimum_ess_per_sign_per_direction=MIN_ESS, secondary='NLL contrasts descriptive only',
        bootstrap=dict(seed=1133, draws=frozen.REPS, unit='paired held round', conditional=True))
    raw = json.dumps(spec, sort_keys=True, separators=(',', ':'), allow_nan=False).encode()
    return dict(protocol_sha256=digest(raw), specification=spec)


def terminals(attempt):
    # Require the full E1100 verifier, including both terminal receipts, physical
    # archive hashes and all accepted training proofs, before extracting labels.
    result = sweep.report(attempt, controller=attempt/'campaign.log')
    devices = result['devices']
    check(result['games'] == 414720 and [d['job'] for d in devices] == list(frozen.PINS)
          and all(d['games'] == 2*STOP*432 for d in devices), 'Missing completed streams')
    return {d['job']: d for d in devices}


def verify_terminal(name, proof, window, sha):
    check(window['terminal'] is True and window['count'] == 2*STOP and proof['job'] == name
          and proof['archive'] == sha and proof['window']['manifest'] == digest(sweep.window.encode(window)),
          'Terminal changed after verification')
    frozen.verify_prefix(window, name)


def schedule(doc):
    decks = doc['decks']
    rows = doc['registrations'][START:STOP]
    check(len(doc['registrations']) == STOP and len(rows) == frozen.MID and all(len(row) == 432 for row in rows),
          'Incomplete replication schedule')
    pairs = np.array([row[:frozen.ORDINARY] for row in rows]).reshape(-1, 2)
    check(all(decks[c]['side'] == 'corp' and decks[r]['side'] == 'runner'
              and decks[c]['format'] == decks[r]['format'] in FORMATS for c, r in pairs),
          'Changed seat or format')
    return decks, rows, pairs


def load():
    root = sweep.plan.TARGET
    attempt = root/frozen.ATTEMPT
    proofs = terminals(attempt)
    with tarfile.open(root/'inputs.tar.gz', 'r|gz') as tar:
        member = next(item for item in tar if item.name == str(sweep.plan.TABLE).replace('\\', '/'))
        raw = tar.extractfile(member).read()
    check(digest(raw) == sweep.plan.registration.TABLE, 'Changed registration table')
    decks, rows, pairs = schedule(json.loads(raw))
    archives = {}
    outcomes = np.empty((2, 2, frozen.MID, frozen.ORDINARY))
    for j, job in enumerate(sweep.plan.jobs()):
        name = job['name']
        check(name == list(frozen.PINS)[j], 'Changed lineage order')
        files, window, sha = published_window.read(attempt, job)
        proof = proofs[name]
        verify_terminal(name, proof, window, sha)
        archives[name] = dict(archive=sha, manifest=proof['window']['manifest'],
                              rates=[proof['training'][k]['rate'] for k in ('lane0', 'lane1')])
        for slot in (0, 1):
            for i, row in enumerate(rows, START):
                key = f'lane{slot}/{i:04d}'
                marker = files[key+'.ready.json']
                hashes = json.loads(marker)['files']
                check(digest(marker) == window['markers'][key]
                      and all(digest(files[key+s]) == hashes[s] for s in ('.json', '.audit.json')),
                      'Unbound training files')
                spec = json.loads(files[key+'.json'])
                audit = json.loads(files[key+'.audit.json'])
                check(spec['seed'] == f'{name}-{slot}/{i}/0' and spec['mode'] == 'policy'
                      and spec['games'] == 432 and spec['pairs'] == [[decks[c], decks[r]] for c, r in row]
                      and audit['streamed'] is True and len(audit['checked']) == 432 and
                      all(d['deal'] == k and d['winner'] in ('corp', 'runner')
                          for k, d in enumerate(audit['checked'])), 'Changed training schedule or audit')
                outcomes[j, slot, i-START] = [d['winner'] == 'corp' for d in audit['checked'][:frozen.ORDINARY]]
        del files
    check(list(archives) == list(frozen.PINS), 'Incomplete terminal readback')
    return decks, pairs, outcomes.mean(axis=1).reshape(2, -1), archives


def decision(rounds, diagnostic):
    """Reuse E1133 paired estimates. Only the ranking contrast gates E1134."""
    check(rounds.shape == (2, STOP-CUT, 3) and np.isfinite(rounds).all()
          and [d['direction'] for d in diagnostic] == list(DIRECTIONS)
          and all(len(d['ess']) == 2 and set(d['by_format']) == set(FORMATS) for d in diagnostic),
          'Incomplete replication estimates')
    stats = frozen.judge(rounds, diagnostic)
    stats.pop('pass_screen')
    passed = (stats['lower'][2] > 0 and all(row[2] > 0 for row in stats['by_direction'])
              and all(all(n >= MIN_ESS for n in d['ess']) and
                      all(d['by_format'][f]['contrast'] > 0 for f in FORMATS) for d in diagnostic))
    return dict(pass_ranking=passed, primary=stats['metrics'][2], estimates=stats)


def score(pin):
    registration = protocol()
    check(registration['protocol_sha256'] == pin, 'Unexpected E1134 protocol')
    decks, pairs, outcomes, archives = load()
    boundary = (CUT-START)*frozen.ORDINARY
    scores, standard, groups, folds = frozen.predict(decks, pairs, outcomes, boundary)
    rounds = np.repeat(np.arange(STOP-CUT), frozen.ORDINARY)
    contrasts, diagnostics = [], []
    for i, direction in enumerate(DIRECTIONS):
        row, info = frozen.contrast(scores[i], outcomes[1-i, boundary:], pairs[boundary:], rounds, standard)
        contrasts.append(row)
        diagnostics.append(dict(direction=direction, **info))
    return dict(**registration, archives=archives, games=int(outcomes.size*2), groups=groups, folds=folds,
                nll_order=['additive', 'within', 'cross'], diagnostics=diagnostics,
                **decision(np.array(contrasts), diagnostics))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument('--protocol', action='store_true')
    mode.add_argument('--score', metavar='PREREGISTERED_SHA256')
    args = parser.parse_args()
    print(json.dumps(protocol() if args.protocol else score(args.score), sort_keys=True, allow_nan=False, indent=2))
