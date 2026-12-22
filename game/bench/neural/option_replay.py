"""E1308. Contrast observable policies, verifying each historical Hold tape.

From operator game/ run option_replay.py HOLD_REPORT_SHA on CPU. The
replay must reproduce every logged menu digest, code and action, not
just the winners. Report observable action drift and conditional score
variation at the frozen Hold manager, before any optimizer operation.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
from option_attribution import attribution, combine
import option_field as field
from option_posterior import fingerprint, targets


def run(pin):
    root = field.cpu()
    spec, pairs, deals = field.schedule(root)
    parent = list(field.pilot.observers(root, field.SLOT))[-1][1]
    net = list(field.pilot.policies(root, field.SLOT))[-1]
    models = field.heads(root, parent, spec, pairs)
    source = root/'plan-field-e1307-hold'
    report = json.loads(field.pilot.checked(source/'report.json', pin))
    require(report['arm'] == 'hold' and report['parent'] == parent and report['inputs'] == field.PINS
            and report['actor'] == field.pilot.ACTOR, 'Unexpected Hold report')
    behavior = fingerprint(models['hold'])
    blocks, residual = [], []
    for start in range(0, field.DEALS, field.N):
        work = source/f'work-{start}.json'
        expected = source/f'accepted-{start}.json'
        require(json.loads(field.pilot.checked(work, report['files'][work.name])) ==
                field.field(spec, deals, start), 'Different registrations')
        actor, evidence = field.rollout(work, net, models['hold'], 'hold')
        require(json.loads(field.pilot.checked(expected, report['files'][expected.name])) == evidence,
                'Nonidentical Hold replay')
        rows, _ = actor.credited(evidence['ends'])
        blocks.append(attribution(actor, models['fixed']))
        residual.append(targets(actor, rows, behavior=behavior))
        print(start, evidence['steps'], flush=True)

    field.pilot.checked(field.pilot.source.EXE, field.pilot.ACTOR)
    field.pilot.checked(source/'report.json', pin)
    stats = combine(blocks)
    windows = sum(x['windows'] for x in residual)
    variance = sum(x['variance'] for x in residual)
    mean2 = sum(x['mean2'] for x in residual)
    require(windows == stats['first']['count'], 'Different manager populations')
    summary = dict(source=pin, games=field.DEALS, actions=stats, conditional=residual, windows=windows,
                   removed=variance/(mean2+variance) if mean2+variance else None, tv=sum(x['tv']*x['windows'] for x in residual)/windows)
    path = root/'option-replay-e1308.json'
    field.pilot.save(path, summary)
    print(sha256(path.read_bytes()).hexdigest(), flush=True)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('pin')
    run(cli.parse_args().pin)
