"""Run E1189 on the supervised pair after the chosen, completed predecessor.

No provisioning. Each independent rollout has a single frozen Runner.
The controller reads every publication back through CPU Torch. Keep all
control panels private on the operator and out of the worker archive.
"""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import time

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import async_snapshot
from checkpoint_window import regular
import peer_follow as peer
import response_deploy as plan
from response_plan import digest, require, ROUNDS
import stream_follow as follow
import stream_space as space


CONTROLS = '56c3ab666956011df08b51049671f00a5ccda119ab693b6d0d06bfd334c2f038'


def cpu():
    path = Path(os.environ['TRACE7_RESPONSE_PYTHON'])
    require(path.is_absolute() and os.environ['CUDA_VISIBLE_DEVICES'] == '-1', 'Use trusted CPU verification')
    return regular(path)


def recover(archive, name, count, terminal, *, destination=None):
    return recover_with(plan, 'response_restore.py', archive, name, count, terminal, destination=destination)


def recover_with(plan, restore, archive, name, count, terminal, *, destination=None):
    require(type(terminal) is bool and type(count) is int and 1 <= count <= ROUNDS
            and (not terminal or count == ROUNDS), 'Wrong response backup progress')
    args = [cpu(), '-IB', HERE/restore, archive, plan.TARGET/'inputs.tar.gz',
            name, str(count), 'complete' if terminal else 'partial']
    if destination is not None:
        args.extend(['--destination', destination])
    result = json.loads(subprocess.check_output(args))
    require(result['name'] == name and result['terminal'] is terminal and result['count'] == count
            and result['counts']['games'] == 432*count and result['smoke'] is False,
            'Changed recovery receipt')
    return result


def validate_upload(job, item, path):
    job.check(item)
    require(job.folder.parent == plan.TARGET.absolute() and job.key == plan.LAUNCH
            and job.spec == plan.jobs()[job.index], 'Changed response upload identity')
    return recover(path, job.name, item.metadata['count'], item.terminal)


def report(folder):
    return endpoints_from_journal(folder, plan, recover)


def endpoints_from_journal(folder, plan, recover):
    """Independently reconstruct the four signed endpoints from the closed outbox."""
    require(folder.parent == plan.TARGET.absolute() and folder.resolve(strict=True) == folder
            and plan.build(check=True)['launch'] == plan.LAUNCH, 'Wrong response report')
    raw = json.loads(regular(folder/'outbox/uploads.json').read_bytes())
    require(raw['version'] == 1 and raw['sha256'] == digest(async_snapshot._encode(raw['rows'])),
            'Changed response journal')
    expected = {j['name']: i%2 for i,j in enumerate(plan.jobs())}
    endpoints, progress = {}, {}
    for row in raw['rows']:
        item = async_snapshot.Item(**row['item'])
        name = item.job
        n = item.metadata['count']
        step, prior = progress.get(name, (0,0))
        require(name in expected and name not in endpoints and item.slot == expected[name]
                and item.plan == plan.LAUNCH and item.metadata['attempt'] == folder.name
                and item.step == step+1 and prior+int(not item.terminal) <= n <= ROUNDS
                and row['record'] == dict(complete=item.terminal, sha256=item.digest, step=item.step),
                'Missing or changed response upload')
        progress[name] = (item.step, n)
        if item.terminal:
            archive = regular(folder/(name+'.tar.gz'))
            require(archive.stat().st_size == item.size and follow.d.digest(archive) == item.digest,
                    'Changed response archive')
            endpoints[name] = dict(recover(archive, name, n, True), archive=item.digest)
    require(set(endpoints) == set(expected) and len({r['checkpoint'] for r in endpoints.values()}) == 4,
            'Missing or duplicated response')
    return dict(plan=plan.LAUNCH, games=sum(x['counts']['games'] for x in endpoints.values()),
                learners=endpoints, controls=CONTROLS)


def contract(folder, receipt, instance, after):
    require(folder.parent == plan.TARGET.absolute() and folder.resolve() == folder
            and after.resolve(strict=True) == after and receipt.resolve(strict=True) == receipt
            and instance == space.shared_failed.INSTANCE, 'Unexpected response handoff')
    prior = follow.predecessor(folder, receipt, instance, after)
    if after.parent.name == space.LAG:
        import lag_results as previous
        require(after.name == space.LAG_ATTEMPT and prior['sha256'] == space.LAG_SELECTION,
                'Expected the E1165 assignment')
        require(not any((folder.parent.parent/space.ROUTE).glob('attempt-*')),
                'A routed successor already exists')
        result = 'lag.verified.json'
    else:
        import route_results as previous
        require(after.parent.name == space.ROUTE and after.name == space.ROUTE_ATTEMPT
                and prior['sha256'] == space.ROUTE_SELECTION
                and json.loads(regular(after/'selection.json').read_bytes())['after']['sha256']
                == space.LAG_SELECTION, 'Expected E1174 after E1165')
        result = 'route.verified.json'
    require(after.parent == previous.plan.TARGET.absolute() and prior['plan'] == previous.protocol().launch,
            'Changed predecessor')
    follow.check_bases(folder, receipt, instance, after, prior)
    return after/result, previous.report


def check_inputs():
    controls = regular(Path('.neural/response-field-e1187/controls.json'))
    require(digest(controls.read_bytes()) == CONTROLS and plan.build(check=True)['launch'] == plan.LAUNCH,
            'Changed comparison controls or response deployment')
    subprocess.run([cpu(), '-IB', HERE/'response_restore.py', '--help'],
                   check=True, stdout=subprocess.DEVNULL)


def verify_prior(path, reader):
    value = json.loads(regular(path).read_bytes())
    require(value == json.loads(json.dumps(reader(path.parent), allow_nan=False)),
            'Changed predecessor evidence')


def safe(receipt, lease, instance):
    d = follow.d
    require(lease['id'] == instance and lease['gpus'] == 2 and d.v.DAILY_LIMIT == 30
            and d.lease.available(receipt, lease) and d.v.watching(receipt)
            and not any(receipt.with_suffix(s).exists() for s in ('.repair','.interrupted','.closing','.closed'))
            and json.loads(regular(receipt).read_bytes()) == lease, 'Unavailable or changed retained pair')


def gate(folder, receipt, key, instance, after):
    """Reconfirm in stream_follow.run, including on controller reattachment."""
    require(key == plan.LAUNCH, 'Unexpected deployment')
    check_inputs()
    proof, reader = contract(folder, receipt, instance, after)
    verify_prior(proof, reader)
    if after.parent.name == space.ROUTE:
        retired = space._pilot_retired(folder, after)
        require(retired or not any(os.path.lexists(folder/name) for name in ('staging.json', 'deployed.json')),
                'Missing Route retirement before response staging')
    lease = json.loads(regular(receipt).read_bytes())
    safe(receipt, lease, instance)
    if not (folder/'claimed.json').exists():
        require(peer.admit('response', receipt, lease), 'Response admission expired')


def standalone(folder, receipt, instance, tools, after, *, run, resume_wait, group, key, validate, predecessor):
    """Wait on a pinned predecessor. Each study revalidates its own inputs at claim."""
    lease = json.loads(regular(receipt).read_bytes())
    safe(receipt, lease, instance)
    validate()
    proof, _ = predecessor(folder, receipt, instance, after)
    identity = dict(follow.selection(folder, receipt, key, instance),
                    after=follow.predecessor(folder, receipt, instance, after))
    if resume_wait:
        original = peer.waiting_files(folder, identity)
    else:
        require(not os.path.lexists(folder), f'Existing {group} attempt')
    require(not any(p != folder for p in folder.parent.glob('attempt-*')),
            f'Expected a single {group} attempt')
    print(f'Verified {group} inputs and predecessor, transfer headroom',peer.room(receipt),flush=True)
    if not run:
        return False
    if not resume_wait:
        folder.mkdir()
    with follow._claim(folder) as lock:
        if resume_wait:
            require(peer.waiting_files(folder, identity) == original
                    and os.path.samestat(os.fstat(lock.fileno()), (folder/'uploads.lock').stat()),
                    'Changed waiter during validation')
        order = follow.sequence(folder, key, after, ())
        follow.pin_sequence(order, receipt, instance, write=not resume_wait)
        follow.wait_turn(folder, receipt, instance, after)
        follow.d.queue.wait_for_idle(receipt, folder.parent)
        while True:
            safe(receipt, lease, instance)
            require(receipt.with_suffix('.idle').is_file() and not os.path.lexists(receipt.with_suffix('.stream')),
                    f'Lost {group} handoff')
            if proof.is_file() and peer.admit(group, receipt, lease):
                break
            time.sleep(15)
        follow.pin_sequence(order, receipt, instance, write=False)
        follow.run(folder, receipt, key, instance, tools, after=after, quoted=True)
    return True


def launch(folder, receipt, instance, tools, after, *, run=False, resume_wait=False):
    if not standalone(folder, receipt, instance, tools, after, run=run, resume_wait=resume_wait,
                      group='response', key=plan.LAUNCH, validate=check_inputs, predecessor=contract):
        return
    result = report(folder)
    proof = folder/'response.verified.json'
    peer.save(proof, result, exclusive=True)
    require(json.loads(regular(proof).read_bytes()) == result, 'Changed terminal verification')
    print('Verified response training',result['games'],flush=True)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('folder', type=Path)
    cli.add_argument('--after', type=Path, required=True)
    cli.add_argument('--receipt', type=Path, required=True)
    cli.add_argument('--instance', type=int, required=True)
    cli.add_argument('--ssm-tools', dest='tools', type=Path, required=True)
    cli.add_argument('--run', action='store_true')
    cli.add_argument('--resume-wait', action='store_true')
    launch(**vars(cli.parse_args()))
