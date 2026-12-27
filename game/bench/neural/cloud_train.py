"""Local controller for one audited, restartable Vast rental. See CLOUD.md."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import sys
import tempfile
import time

from checkpoint_archive import CheckpointArchive


IMAGE = 'pytorch/pytorch:2.9.1-cuda12.8-cudnn9-runtime'
LANES = ('scratch', 'imitation')
DISK = 24
PAYLOAD = ('source.tar.gz', 'bun', 'trace7-sim')
FLAGS = ('--resumable --exe ./trace7-sim --runtime ./bun --captions --run-history '
         '--forced-passes --stream-audit --repair-mismatches --parallel 384 '
         '--kl-penalty .2 --entropy .003 --length 16 --batch 1024 --seed 17 --epochs 2 '
         '--resident --device cuda --bf16 --cuda-graphs --compact-graphs '
         '--packed-rollout --defer-hashes').split()


def digest(path):
    h = sha256()
    with path.open('rb') as f:
        while chunk := f.read(1024**2):
            h.update(chunk)
    return h.hexdigest()


def credentials(ssm_tools, names):
    # Use the operator's account-pinned Store. Never use the worker's environment.
    sys.path.insert(0, str(ssm_tools.resolve(strict=True)))
    from store import Store, OPERATOR_PROFILE
    prefix = 'access/trace7/neural/'
    values = Store(OPERATOR_PROFILE).values([prefix + k for k in names])
    return [values[prefix + k] for k in names]


def archives(run, value):
    import boto3
    from botocore.config import Config
    obj = json.loads(value)
    if not re.fullmatch(r'https://[0-9a-f]{32}\.r2\.cloudflarestorage\.com', obj['endpoint']):
        raise ValueError('Expected private R2 endpoint')
    cfg = Config(region_name=obj['region'], signature_version='s3v4',
                 s3={'addressing_style': 'path'}, proxies={}, connect_timeout=8, read_timeout=45,
                 request_checksum_calculation='when_required', response_checksum_validation='when_required',
                 retries={'total_max_attempts': 4, 'mode': 'standard'})
    s3 = boto3.client('s3', endpoint_url=obj['endpoint'], config=cfg,
                      aws_access_key_id=obj['access_key_id'], aws_secret_access_key=obj['secret_access_key'])
    return {lane: CheckpointArchive(s3, obj['bucket'], obj['prefix'].rstrip('/'), run, lane)
            for lane in LANES}


def recipe(root, lane, *, data=None, initial=None):
    base = data if data else root / lane
    rounds = json.loads((base / 'workload.json').read_bytes())['rounds']
    if not rounds or any(r['games'] != 432 for r in rounds):
        raise ValueError('Expected one or more 432-game rounds')
    return dict(version=1, lane=lane, image=IMAGE, teacher_free=lane == 'scratch',
                source=digest(root / 'source.tar.gz'), initial=initial or digest(base / 'initial.pt'),
                workload=digest(base / 'workload.json'), rounds=len(rounds),
                flags=FLAGS + ['--iterations', str(len(rounds)), '--lr', '3e-6' if lane == 'scratch' else '6e-6'])


def prepare(root, stores):
    for lane, archive in stores.items():
        base = root / lane
        content = (json.dumps(recipe(root, lane), sort_keys=True) + '\n').encode()
        plan = base / 'plan.json'
        if not plan.exists():
            with plan.open('xb') as file:
                file.write(content)
        if plan.read_bytes() != content:
            raise ValueError('Recipe changed, use a fresh run')
        files = {name: base / name for name in ('initial.pt', 'plan.json', 'workload.json')}
        record = archive.publish(0, files)
        with tempfile.TemporaryDirectory(dir=base) as tmp:
            dest = Path(tmp) / 'restored'
            if (archive.restore(dest, 0) != record
                    or any(digest(dest / k) != digest(v) for k, v in files.items())):
                raise RuntimeError('Initial restore mismatch')
        print(lane, 'initial verified', record['files']['initial.pt']['sha256'], flush=True)

def restore(root, stores, folder):
    pending = {}
    for lane, archive in stores.items():
        dest = folder / lane
        record = archive.restore(dest)
        step = record['step']
        plan = json.loads((dest / 'plan.json').read_bytes())
        local = root / lane
        if (local / 'initial.pt').is_file() and (local / 'workload.json').is_file():
            expected = recipe(root, lane)
        else:
            # The authenticated operator can recover the original controls
            # from generation zero, even if only the source archive remains.
            start = archive.restore(folder / (lane + '-origin'), 0) if step else record
            expected = recipe(root, lane, data=dest, initial=start['files']['initial.pt']['sha256'])
        if plan != expected or digest(dest / 'workload.json') != plan['workload']:
            raise ValueError('Mismatched restore, source, or recipe')
        if step > plan['rounds']:
            raise ValueError('Unexpected checkpoint past schedule')
        print('restored', lane, step, '/', plan['rounds'], flush=True)
        if step < plan['rounds']:
            pending[lane] = (plan, step)
    return pending


def training_command(lane, plan, step, sha, workers):
    import shlex
    if lane not in LANES or lane != plan['lane'] or not 0 <= step < plan['rounds']:
        raise ValueError('Unexpected starting point')
    if not re.fullmatch('[a-f0-9]{64}', sha):
        raise ValueError('Expected SHA-256')
    weight = f'{lane}/' + (f'{step - 1:04d}.pt' if step else 'initial.pt')
    args = ['--resume', weight, '--resume-sha256', sha] if step else ['--checkpoint', weight]
    return shlex.join(['python', '-B', '-u', 'bench/neural/native.py', f'{lane}/workload.json',
                       f'{lane}/train', *args, *plan['flags'], '--audit-workers', str(workers)])


def execute(ssh, cmd):
    channel = ssh.get_transport().open_session(timeout=30)
    channel.set_combine_stderr(True)
    channel.settimeout(120)
    channel.exec_command(cmd)
    channel.shutdown_write()
    with channel:
        data = channel.makefile('rb').read(65537)
        if len(data) > 65536 or channel.recv_exit_status() != 0:
            raise RuntimeError('Worker command failed: ' + repr(data[-600:]))
        return data.decode().strip()


def send(sftp, local, name):
    sftp.put(str(local), name)
    return f'{digest(local)}  {name}'


def receive(sftp, name, path, limit):
    size = sftp.stat(name).st_size
    if not 0 < size <= limit:
        raise ValueError('Unexpected download size')
    with sftp.open(name, 'rb') as src, path.open('xb') as dst:
        src.prefetch(size, max_concurrent_requests=64)
        left = size
        while left:
            block = src.read(min(left, 1024**2))
            if not block:
                raise ValueError('Short download')
            left -= len(block)
            dst.write(block)


def status(sftp, path):
    try:
        with sftp.open(path, 'rb') as f:
            data = f.read(8).strip()
        if not data.isdigit():
            raise ValueError('Invalid worker status')
        return int(data)
    except FileNotFoundError:
        return None


def start(ssh, prefix, command, base):
    import shlex
    if not re.fullmatch('[a-z0-9/-]+', base):
        raise ValueError('Unsafe job name')
    body = f'{command}; echo $? > {base}.tmp && mv {base}.tmp {base}.exit'
    execute(ssh, prefix + f'(nohup bash -c {shlex.quote(body)} </dev/null >{base}.log 2>&1 &)')


def monitor(connect, ssh, directory, base, callback, poll=5):
    """Reattach to a detached job without rerunning a command on ambiguous failure."""
    import paramiko
    fingerprint = ssh.get_transport().get_remote_server_key().fingerprint
    for attempt in range(4):
        try:
            with ssh.open_sftp() as files:
                files.get_channel().settimeout(90)
                files.chdir(directory)
                while True:
                    code = status(files, base + '.exit')
                    callback(ssh, files, code)
                    if code is not None:
                        if code:
                            raise RuntimeError(f'{base} failed with exit code {code}')
                        return ssh
                    time.sleep(poll)
        except (EOFError, OSError, paramiko.SSHException) as exc:
            if attempt == 3 or isinstance(exc, (FileNotFoundError, FileExistsError, PermissionError)):
                raise
            print('reconnecting', base, type(exc).__name__, flush=True)
            ssh = connect(reconnect=True)
            if ssh.get_transport().get_remote_server_key().fingerprint != fingerprint:
                raise RuntimeError('Worker host key changed')


def diagnostics(files, lane, local, step, *, failed):
    """Collect bounded, untrusted replay data separately from recovery state."""
    stem = f'{step:04d}'
    suffixes = ['failed.json'] if failed else ['provisional.json', 'disputed.json', 'audit.json', 'choices.json']
    for suffix in ['json', *suffixes]:
        name = stem + '.' + suffix
        if (local / name).exists():
            continue
        with tempfile.TemporaryDirectory(dir=local) as tmp:
            path = Path(tmp) / name
            try:
                receive(files, f'{lane}/train/{name}', path, 32 * 1024**2)
            except FileNotFoundError:
                continue
            path.replace(local / name)


def train(connect, ssh, directory, folder, lane, plan, step, archive, workers):
    local = folder / lane
    name = f'{step - 1:04d}.pt' if step else 'initial.pt'
    sha = digest(local / name)
    repair = int('--repair-mismatches' in plan['flags'] and workers > 0)
    prefix = ('cd ' + directory + ' && export PATH="$PWD:/opt/conda/bin:$PATH" '
              f'OMP_NUM_THREADS=2 MKL_NUM_THREADS=2 TRACE7_POLICY_THREADS={min(6, workers)} '
              f'TRACE7_REPLAY_REJECTIONS={repair} && ')
    validate = f'python -B bench/neural/cloud_check.py {lane}/plan.json {lane}/workload.json '
    if execute(ssh, prefix + validate + f'{lane}/{name} {step}').splitlines()[-1] != sha:
        raise RuntimeError('Starting digest mismatch')
    print('training', lane, 'from', step, 'replay_rejections', repair, flush=True)
    cmd = training_command(lane, plan, step, sha, workers)
    base = lane + '/trainer'
    start(ssh, prefix, cmd, base)

    def backup(client, files, code):
        nonlocal step
        if code is not None and not (local / 'trainer.log').exists():
            with tempfile.TemporaryDirectory(dir=local) as tmp:
                path = Path(tmp) / 'trainer.log'
                receive(files, base + '.log', path, 16 * 1024**2)
                path.replace(local / 'trainer.log')
        while step < plan['rounds']:
            name = f'{step:04d}.pt'
            remote = f'{lane}/train/{name}'
            try:
                files.stat(remote)
            except FileNotFoundError:
                if code == 0:
                    raise ValueError('Missing completed checkpoint')
                if code is not None:
                    diagnostics(files, lane, local, step, failed=True)
                return
            checked = execute(client, prefix + validate + f'{remote} {step + 1}').splitlines()[-1]
            with tempfile.TemporaryDirectory(dir=local) as tmp:
                path = Path(tmp) / name
                receive(files, remote, path, 128 * 1024**2)
                if digest(path) != checked:
                    raise ValueError('Worker checkpoint changed during download')
                path.replace(local / name)
            bundle = {k: local / k for k in (name, 'workload.json', 'plan.json')}
            archive.publish(step + 1, bundle)
            step += 1
            print('verified', lane, step, checked, time.time(), flush=True)
            diagnostics(files, lane, local, step - 1, failed=False)

    return monitor(connect, ssh, directory, base, backup)


def worker(connect, root, folder, pending, stores, workers):
    ssh = connect()
    from uuid import uuid4
    directory = '/tmp/trace7-' + uuid4().hex
    execute(ssh, f'mkdir -m700 {directory}')
    with ssh.open_sftp() as sftp:
        sftp.get_channel().settimeout(100)
        sftp.chdir(directory)
        hashes = [send(sftp, root / k, k) for k in PAYLOAD]
        hashes.append(send(sftp, Path(__file__).with_name('cloud_check.py'), 'cloud_check.py'))
        for lane, (_, step) in pending.items():
            sftp.mkdir(lane)
            for name in ('workload.json', 'plan.json', f'{step - 1:04d}.pt' if step else 'initial.pt'):
                hashes.append(send(sftp, folder / lane / name, f'{lane}/{name}'))
        check = '\n'.join(hashes)
        (folder / 'uploaded.sha256').write_text(check + '\n')
        result = execute(ssh, f"cd {directory} && export PATH=/opt/conda/bin:$PATH && "
                         f"echo '{check}' | sha256sum -c --quiet - && tar xzf source.tar.gz && "
                         "mv cloud_check.py bench/neural/ && chmod 700 bun trace7-sim && ./bun --version && "
                         "python -c 'import torch,numpy; print(torch.__version__, torch.cuda.get_device_name(0))'")
        print('worker', repr(result[-140:]), flush=True)
    for lane, (plan, step) in pending.items():
        ssh = train(connect, ssh, directory, folder, lane, plan, step, stores[lane], workers)
    return ssh


def main():
    from cloud_vast import Vast, launch, release, watchdog, connect
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--ssm-tools', required=True, type=Path)
    p.add_argument('root', type=Path)
    commands = p.add_subparsers(dest='action', required=True)
    for name in ('prepare', 'restore', 'prune', 'offers'):
        commands.add_parser(name)
    for name in ('watch', 'release'):
        commands.add_parser(name).add_argument('receipt', type=Path)
    run = commands.add_parser('run')
    run.add_argument('--max-hourly', required=True, type=float)
    run.add_argument('--minutes', required=True, type=int)
    run.add_argument('--market', choices=('bid', 'on-demand'), default='bid')
    run.add_argument('--cushion', type=float, default=.0001)
    args = p.parse_args()
    root = args.root.resolve(strict=True)
    if root.parent != Path(__file__).resolve().parents[2] / '.neural':
        p.error('Use an experiment directory directly below game/.neural')
    if args.action in ('prepare', 'run'):
        from cloud_bundle import check_referee
        check_referee(root / 'source.tar.gz')
    if args.action in ('watch', 'release', 'offers', 'run'):
        vast = Vast(*credentials(args.ssm_tools, ['vast-api-key']))
        if args.action == 'offers':
            return vast.offers(DISK, 1)
        if args.action in ('watch', 'release'):
            if args.receipt.resolve(strict=True).parent.parent != root:
                p.error('Expected receipt for this experiment')
            return (watchdog if args.action == 'watch' else release)(vast, args.receipt)
    stores = archives(root.name, *credentials(args.ssm_tools, ['r2-checkpoints']))
    if args.action == 'prepare':
        return prepare(root, stores)
    if args.action == 'prune':
        for lane, archive in stores.items():
            print('retired', lane, archive.prune())
        return
    from uuid import uuid4
    folder = root / ('attempt-' + uuid4().hex)
    folder.mkdir()
    print('attempt', folder, flush=True)
    pending = restore(root, stores, folder)
    if args.action == 'restore':
        return
    if not pending:
        for lane, store in stores.items():
            print('retired', lane, store.prune())
        return
    import paramiko  # Ensure controller dependencies exist before spending.
    if not 1 <= args.minutes <= 1440 or not 0 < args.max_hourly < float('inf'):
        p.error('Specify a positive hourly ceiling and at most 24 hours per invocation')
    for file in [*(root / k for k in PAYLOAD), Path(__file__).with_name('cloud_check.py')]:
        if not file.is_file() or file.is_symlink():
            p.error(f'Missing regular payload {file.name}')
    cmd = [str(Path(__file__).resolve()), '--ssm-tools', str(args.ssm_tools.resolve()), str(root)]
    from contextlib import ExitStack
    lease, receipt, offer = launch(vast, folder, cmd, DISK, IMAGE, args.minutes, args.max_hourly,
                                   market=args.market, cushion=args.cushion)
    try:
        with ExitStack() as stack:
            def connection(*, reconnect=False):
                return stack.enter_context(connect(vast, lease, receipt, reconnect=reconnect))
            worker(connection, root, folder, pending, stores, min(12, int(offer['cpu_cores_effective']) - 2))
    finally:
        release(vast, receipt)
        failed = sys.exc_info()[0] is not None
        for lane, store in stores.items():
            try:
                print('retired', lane, store.prune(), flush=True)
            except Exception:
                if not failed:
                    raise
                print('Retry prune for', lane, flush=True)


if __name__ == '__main__':
    main()
