"""Stage a sealed input delta two independent campaigns ahead during self-play.

This operator cannot claim a job. It uses only the inputs directory, never
a lane or the current job's outputs. Normal deployment checks the hash again.
"""
import argparse
import json
import os
from pathlib import Path
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dual_queue as dual
from rated_traffic import QuotedBudget
import stream_follow as follow
from stream_follow import check


class Allowance:
    """Limit this optional transfer, including retries, inside the usual ledger."""

    def __init__(self, budget, guard, limit):
        self.budget, self.guard, self.remaining = budget, guard, limit

    def reserve(self, n):
        self.guard()
        check(type(n) is int and 0 < n <= self.remaining, 'Delta exceeds prefetch allowance')
        self.budget.reserve(n)
        self.remaining -= n


def pending(path):
    check(path == path.resolve(strict=True) and {x.name for x in path.iterdir()} == {'selection.json', 'uploads.lock'}
          and all(p.is_file() and not p.is_symlink() for p in path.iterdir()), 'Expected unclaimed waiter')


def cache(ssh, source, target, key, budget):
    name = dual.directory_for(key, 'inputs')
    sha = dual.digest(target/'inputs.tar.gz')
    check(sha == json.loads((target/'jobs.json').read_bytes())['inputs'], 'Wrong target archive')
    budget.guard()
    # Never rotate any existing directory, even an interrupted prefetch.
    free = int(dual.execute(ssh, f'test ! -e {name} && test ! -L {name} && df -B1 --output=avail /tmp | tail -1'))
    check(free > (10 << 30) + 2*(target/'inputs.tar.gz').stat().st_size, 'Not enough temporary space')
    dual.workspace(ssh, name, ['reports'], [])

    def no_retry(**kwargs):
        raise RuntimeError('Leave interrupted setup to normal deployment')

    ssh, checks = dual.stage_delta(no_retry, ssh, name, target/'inputs.tar.gz', sha, [source], budget)
    budget.guard()
    check(checks == [sha+'  inputs.tar.gz'], 'No verified delta, leave staging to the controller')
    dual.execute(ssh, f'cd {name} && test -f inputs.tar.gz && ! test -L inputs.tar.gz && '
                      f"echo '{sha}  inputs.tar.gz' | sha256sum -c --quiet -")
    return sha


def chain(slots, receipt, instance):
    check(len(slots) == len(set(p.parent for p in slots)) == 3
          and all(p == p.resolve(strict=True) for p in (*slots, receipt)),
          'Expected three distinct canonical attempts')
    keys, hashes = [], []
    for i, folder in enumerate(slots):
        pin = folder/'selection.json'
        raw = pin.read_bytes()
        row = json.loads(raw)
        key = row['plan']
        check(not pin.is_symlink() and not os.path.lexists(folder/'sequence.json'),
              'Expected independent launches')
        if i:
            pending(folder)
            prior = follow.predecessor(folder, receipt, instance, slots[i-1])
            check(row.pop('after', None) == prior and prior['sha256'] == hashes[-1],
                  'Non-adjacent queued jobs')
        else:
            row.pop('after', None)
        check(row == follow.selection(folder, receipt, key, instance) and pin.read_bytes() == raw,
              'Changed queued plan')
        keys.append(key)
        hashes.append(dual.digest(pin))
    return keys, hashes


def run(receipt, active, middle, future, instance, ssm_tools, *, transfer=False):
    slots = (active, middle, future)
    keys, hashes = chain(slots, receipt, instance)
    lease = json.loads(receipt.read_bytes())
    token = json.loads(receipt.with_suffix('.stream').read_bytes())
    claim = active/'claimed.json'
    check(token['claimed'] == str(claim) and token['host'] == json.loads(claim.read_bytes())['host'],
          'Expected active owner')
    check(token['campaign'] == hashes[0] and json.loads((active/'deployed.json').read_bytes())['key'] == keys[0],
          'Unverified active deployment')

    def guard():
        dual.lease.check_stream(receipt, token)
        pending(middle)
        pending(future)
        check(all(dual.digest(p/'selection.json') == h for p, h in zip(slots, hashes, strict=True))
              and dual.v.watching(receipt) and time.time()+1200 < dual.v.project_deadline(receipt, lease),
              'Changed selection or insufficient lease')

    guard()
    if not transfer:
        return keys[-1]
    vast = dual.v.Vast(*dual.credentials(ssm_tools, ['vast-api-key']))
    dual.lease.check(vast, receipt, lease)
    budget = Allowance(QuotedBudget(receipt, vast, lease, guard), guard, 80 << 20)
    budget.reserve(1 << 20)
    with dual.v.connect(vast, lease, receipt, reconnect=True, fingerprint=token['host']) as ssh:
        check(ssh.get_transport().get_remote_server_key().fingerprint == token['host'], 'Different host')
        sha = cache(ssh, (active.parent, keys[0]), future.parent, keys[-1], budget)
    guard()
    return dict(plan=keys[-1], inputs=sha, booked=(80 << 20)-budget.remaining)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ('receipt', 'active', 'middle', 'future'):
        parser.add_argument(key, type=lambda value: Path(value).absolute())
    parser.add_argument('--instance', type=int, required=True)
    parser.add_argument('--ssm-tools', type=Path, required=True)
    parser.add_argument('--transfer', action='store_true')
    print(json.dumps(run(**vars(parser.parse_args()))))
