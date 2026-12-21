"""Preview, then retire ONLY verified deployed input duplicates of closed dual jobs.

The trusted operator must first authenticate the worker, verify terminal archives,
and exclude concurrent deployments or reuse on this plan. Pass the independently
pinned dual launch digest. Save the shared delta base unless explicitly retiring
it. On interruption run a fresh preview. No local or remote discovery of jobs.
"""
import base64
import json
from pathlib import Path
import re
import shlex
import zlib

import dual_queue as d
import segment_plan


def _pinned_pair(root, launch, plan, lanes, files):
    # Accept only the original complete pairs. E525 shares its script name
    # with the failed E491 attempt, which must remain ineligible.
    if root.name == 'cloud-integrated-e470':
        import integrated_plan as study
    elif root.name == 'cloud-eval-e488':
        import eval_plan as study
    elif root.name == 'cloud-guard-e498':
        import guard_plan as study
    elif root.name == 'cloud-gather-e505':
        import gather_plan as study
    elif root.name == 'cloud-mps-e520':
        import mps_plan as study
    elif root.name == 'cloud-join-e525':
        import join_retry_plan as study
    elif root.name == 'cloud-lean-e532':
        import lean_plan as study
    elif root.name == 'cloud-streams-e578':
        import streams_plan as study
    elif root.name == 'cloud-readout-e593':
        import readout_plan as study
    elif root.name == 'cloud-union-e606':
        import union_plan as study
    elif root.name == 'cloud-encoder-e631':
        import encoder_graph_plan as study
    else:
        # Earlier plans have no jobs() builder. Bind the entire manifest
        # to the independent reader, including cache and output paths.
        from horizon_spec import LONG_LAUNCH, LONG_PLAN, LONG_QUEUE
        from index_replicates import STUDIES, fingerprint
        if root.name in ('cloud-catalogue-e200', 'cloud-clock-e217'):
            manifest, expected = STUDIES[root.name]
        elif root.name == LONG_QUEUE:
            manifest, expected = LONG_PLAN, LONG_LAUNCH
        else:
            return False
        if launch != expected or fingerprint([plan, lanes, files]) != manifest:
            raise ValueError('Changed archived launch or manifest')
        return True
    if launch != study.LAUNCH or (plan['jobs'], lanes) != study.jobs():
        raise ValueError('Changed replay launch, jobs or lanes')
    return True


def _training_inputs(root, launch, jobs, lanes, files):
    """Only the original staged parents and peer inputs, never a trained output."""
    peers = {}
    if root.name in ('cloud-peer-ab-e541', 'cloud-peer-cd-e541'):
        import peer_plan
        study = peer_plan.study(root.name.split('-')[2])
        expected = peer_plan.jobs(study)
        peers = {f'.neural/peers-e538/peer-{i}.pt': pin for i, pin in enumerate(peer_plan.PEERS)}
    elif root.name == 'cloud-late-e834':
        import late_plan as study
        import phase_weight_plan
        # E834 uses the same two canonical parent paths. Rebuild both
        # commands through queue_late.job without needing the E449 archive.
        expected = phase_weight_plan.jobs(study)
    elif root.name in ('cloud-circuit-e851', 'cloud-relay-e859', 'cloud-stride-e900'):
        if root.name == 'cloud-stride-e900':
            import stride_plan as study
        elif root.name == 'cloud-relay-e859':
            import relay_plan as study
        else:
            import circuit_plan as study
        # Unlike E712, each lane has its own parent. Only the four staged
        # copies below study/ qualify, never scratch.pt or a trained tip.
        if (not re.fullmatch('[a-f0-9]{64}', launch) or launch != study.LAUNCH
                or jobs != study.jobs() or lanes != [[k] for k in study.SEEDS]):
            raise ValueError('Changed training input assignment')
        course = study.course(root)
        pins = {path: course.parents[name][lane]['checkpoint'] for name, lane, path in study.paths()}
        if len(set(pins.values())) != 4 or not pins.items() <= files.items():
            raise ValueError('Changed training input content')
        return pins
    else:
        if root.name == 'cloud-span-e542':
            import span_plan as study
        elif root.name == 'cloud-range-e712':
            import range_plan as study
        elif root.name == 'cloud-switch-e546':
            import switch_plan as study
        elif root.name == 'cloud-group-e549':
            import group_plan as study
        elif root.name == 'cloud-phase-e556':
            import phase_weight_plan as study
        elif root.name == 'cloud-baseline-e565':
            import baseline_plan as study
        elif root.name == 'cloud-tiling-e599':
            import tiling_plan as study
        elif root.name == 'cloud-shared-e721':
            import shared_plan as study
        elif root.name == 'cloud-shared-e763':
            import shared_retry_plan as study
        elif root.name == 'cloud-frontier-e849':
            import frontier_plan as study
        elif root.name == 'cloud-stream-e844':
            import stream_plan as study
        elif root.name == 'cloud-interaction-e815':
            import interaction_plan as study
        elif root.name == 'cloud-cost-e803':
            import menu_cost_plan as study
        elif root.name == 'cloud-balance-e786':
            import balance_plan as study
        elif root.name == 'cloud-mechanics-e770':
            import mechanics_plan as study
        else:
            return {}
        expected = study.jobs()
    from warm_plan import parent_file
    pins = {parent_file(name): study.PARENTS[name] for name in study.SEEDS} | peers
    if (study.TARGET.name != root.name or launch != study.LAUNCH or jobs != expected
            or lanes != [[name] for name in study.SEEDS] or not pins.items() <= files.items()):
        raise ValueError('Changed training input assignment or content')
    return pins


def _inputs(root, launch):
    paths = [root / p for p in ('jobs.json', 'lanes.json', 'files.json', 'inputs.tar.gz')]
    if any(not p.is_file() or p.resolve(strict=True) != p.absolute() for p in paths):
        raise ValueError('Expected canonical local package files')
    stamps = [p.stat() for p in paths]
    groups, key, _ = d.plan(root)
    if launch != key:
        raise ValueError('Changed dual launch')
    plan, lanes, files = segment_plan.read_plan(root)
    if groups != d.partition(plan['jobs'], lanes):
        raise ValueError('Changed job assignment')
    segment_plan.members(root, plan, files)
    if any((s.st_dev, s.st_ino, s.st_size, s.st_mtime_ns, s.st_ctime_ns) !=
           (t.st_dev, t.st_ino, t.st_size, t.st_mtime_ns, t.st_ctime_ns)
           for s, t in zip(stamps, (p.stat() for p in paths))):
        raise ValueError('Local package changed during verification')
    outputs, sources = set(), set()
    pinned = _pinned_pair(root, launch, plan, lanes, files)
    for job in plan['jobs']:
        args = job['args']
        # The submission benchmarks take a workload before the result path.
        # Timing-only jobs have no result directory and publish their log.
        ordinary = (args[0].endswith('/native_trial.py') and job['outputs']
                    and args[1] == job['outputs'][0])
        submission = (args[0] == '.neural/actor-a-source/bench/neural/submission_bench.py'
                      and len(args) >= 3 and args[1] == '.neural/actor-a-source/workload.json'
                      and args[1] in files and job['outputs'] == [args[2]]
                      and args[2] == '.neural/'+job['name'])
        timing = (not job['outputs'] and len(args) == 3 and args[1] == '--order' and (
            (args[0] == '.neural/recent-source/bench/neural/phase_bench.py'
             and args[2] in ('serial-first', 'overlap-first')) or
            (args[0] in ('.neural/actor-a-source/bench/neural/bag_trial.py',
                         '.neural/actor-a-source/bench/neural/link_trial.py',
                         '.neural/actor-a-source/bench/neural/board_trial.py',
                         '.neural/actor-a-source/bench/neural/overlap_menu.py',
                         '.neural/actor-a-source/bench/neural/ordered_trial.py')
             and args[2] in ('control-first', 'menu-first'))))
        replay = (not job['outputs'] and len(args) == 3 and args[1] == '--slot'
                  and args[0] in ('.neural/bounded-ab-source/bench/neural/actor_cuda.py',
                                  '.neural/bounded-ab-source/bench/neural/queue_projection.py')
                  and args[2] in ('0', '1'))
        if args[0] not in files or not (ordinary or submission or timing or replay or pinned):
            raise ValueError('Expected native dual jobs or recognized benchmarks')
        sources.add(args[0].split('/bench/')[0])
        outputs.update(job['outputs'])
        if '--control-cache' in args:
            outputs.add(args[args.index('--control-cache') + 1])
    # members() has already checked canonical paths, type, suffix and every hash.
    allow = _training_inputs(root, launch, plan['jobs'], lanes, files)
    if root.name == 'cloud-stride-e900':
        # This second copy of the verifier is specific to the E901 crossover.
        # Assert the entire tree identity before including any of its members.
        import stride_referee
        stride_referee.verify(files)
        sources.add(stride_referee.PRIVATE.rstrip('/'))
    for path, sha in files.items():
        directory = '/'.join(path.split('/')[:2])
        if directory in outputs:
            raise ValueError('Input overlaps a result directory')
        if (directory in sources or path == 'bun'
                or re.fullmatch(r'\.neural/progress-e[0-9]+[a-z]?', path)
                or re.fullmatch(r'\.neural/long-[def]/(?:horizon-(?:scratch|past)|(?:scratch|imitation)-\d{6})\.pt', path)):
            allow[path] = sha
    return lanes, allow, plan['inputs']


def make(root: Path, launch: str, *, seed=False, commit=None) -> str:
    """Build a bounded, self-contained Linux worker command for dual_queue.execute."""
    if (type(seed) is not bool or not re.fullmatch('[a-f0-9]{64}', launch)
            or commit is not None and not re.fullmatch('[a-f0-9]{64}', commit)):
        raise ValueError('Invalid plan or preview token')
    return _command([launch, *_inputs(Path(root), launch), seed, commit])


def _command(payload):
    raw = json.dumps(payload, separators=(',', ':')).encode()
    encoded = base64.b64encode(zlib.compress(raw)).decode()
    cmd = 'python -IBc ' + shlex.quote(_WORKER + '\nmain(' + repr(encoded) + ')\n')
    if len(cmd) > 60000:
        # The private E901 tree repeats hashes beyond DEFLATE's dictionary.
        # Keep every path and full digest, even when both trees are identical.
        import lzma
        encoded = base64.b64encode(lzma.compress(raw)).decode()
        cmd = 'python -IBc ' + shlex.quote(_WORKER + '\nimport lzma\nmain(' + repr(encoded) + ', lzma.decompress)\n')
    if len(cmd) > 60000:
        raise ValueError('Manifest too large for a single SSH request')
    return cmd


def retire(ssh, root: Path, launch: str, *, seed=False, commit=None) -> dict:
    """Preview by default. Pass commit=preview['token'] with the same arguments."""
    return _execute(ssh, make(root, launch, seed=seed, commit=commit), launch, seed, commit)


def _execute(ssh, command, launch, seed, commit):
    row = json.loads(d.execute(ssh, command))
    if (row['launch'] != launch or row['seed'] is not seed or row['committed'] is not (commit is not None)
            or not re.fullmatch('[a-f0-9]{64}', row['token'])
            or commit is not None and row['token'] != commit):
        raise ValueError('Unexpected retirement response')
    return row


_WORKER = r'''
import base64, fcntl, hashlib, json, os, stat, zlib
from contextlib import contextmanager, ExitStack

DIR = os.O_DIRECTORY | os.O_RDONLY | os.O_NOFOLLOW
def check(ok, reason):
    if not ok:
        raise RuntimeError(reason)

def canonical(fd, path):
    check(os.readlink('/proc/self/fd/' + str(fd)) == path, 'Moved or aliased path')

@contextmanager
def parent(root, path):
    fd, base = root
    *parts, leaf = path.split('/')
    with ExitStack() as stack:
        for part in parts:
            fd = os.open(part, DIR, dir_fd=fd)
            stack.callback(os.close, fd)
            base += '/' + part
        canonical(fd, base)
        yield fd, leaf, base + '/' + leaf

def stamp(s):
    check(stat.S_ISREG(s.st_mode) and s.st_nlink == 1, 'Expected regular single-link file')
    return (s.st_dev, s.st_ino, s.st_mode, s.st_size, s.st_mtime_ns, s.st_ctime_ns)

def identity(fd, leaf):
    return stamp(os.stat(leaf, dir_fd=fd, follow_symlinks=False))

def verify(root, path, expected):
    # Missing input paths, including removed source subtrees, are harmless.
    with ExitStack() as stack:
        try:
            fd, leaf, full = stack.enter_context(parent(root, path))
            before = identity(fd, leaf)
        except FileNotFoundError:
            return None
        with os.fdopen(os.open(leaf, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK, dir_fd=fd), 'rb') as f:
            canonical(f.fileno(), full)
            check(stamp(os.fstat(f.fileno())) == before, 'Changed before read')
            digest = hashlib.sha256()
            for block in iter(lambda: f.read(1 << 20), b''):
                digest.update(block)
            check(stamp(os.fstat(f.fileno())) == before == identity(fd, leaf), 'Changed during read')
            check(digest.hexdigest() == expected, 'Unexpected digest at ' + path)
        return before

def idle(roots):
    for fd, base in roots.values():
        canonical(fd, base)
        check(not any(p.startswith('active') for p in os.listdir(fd)), 'Active worker')

def main(encoded, unpack=zlib.decompress):
    launch, lanes, files, archive, seed, commit, *strict = json.loads(unpack(base64.b64decode(encoded)))
    rejected = bool(strict and archive is not None)
    if rejected:
        # E593 and E721 only. Pin the launch, slots, input allowlist,
        # seed, deployment evidence, logs, exits and any surviving weights.
        scope = json.dumps([launch, lanes, files, archive, seed, *strict], sort_keys=True, separators=(',', ':'))
        check(hashlib.sha256(scope.encode()).hexdigest() in {
              'de9abb71c4bc8a270db68b7b678d24c1b55e00bec6b1fc319a7d1ba9bd01bfcd',
              '092e10dee02f0f7a3f44829acef61b44463dfe2c53709ace12546fd792d357ac'},
              'Unrecognized rejected measurement')
    elif strict:
        check(len(strict) == 1 and archive is None and seed is False
              and set(strict[0]) == set(files) == {'0', '1'}, 'Invalid protected checkpoint scope')
    with ExitStack() as stack:
        roots = {}
        for slot in (['0','1','inputs'] if seed else ['0','1']):
            base = '/tmp/trace7-' + hashlib.sha256((launch + '/' + slot).encode()).hexdigest()[:24]
            try:
                fd = os.open(base, DIR)
            except FileNotFoundError:
                if slot == 'inputs':
                    continue
                raise
            stack.callback(os.close, fd)
            canonical(fd, base)
            fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
            roots[slot] = fd, base
        idle(roots)
        markers = []
        for slot, jobs in enumerate([] if rejected else lanes):
            for job in jobs:
                path = 'reports/' + job + '.exit'
                info = verify(roots[str(slot)], path, hashlib.sha256(b'0\n').hexdigest())
                check(info is not None, 'Missing terminal marker')
                markers.append((str(slot), path, info))

        pending, slots = [], {}
        for slot, root in roots.items():
            if strict and slot != 'inputs':
                # Sparse terminal archives have commitments instead of some
                # original weights. Bind every receipt and survivor to the
                # preview and recheck them just like the terminal markers.
                protected = strict[0][slot]
                inputs = files if rejected else files[slot]
                check(protected and not protected.keys() & inputs.keys(), 'Overlapping protected scope')
                for path, sha in sorted(protected.items()):
                    info = verify(root, path, sha)
                    check(info is not None, 'Missing protected evidence at ' + path)
                    markers.append((slot, path, info))
            if archive is None:
                check(not seed and slot in ('0', '1'), 'Unexpected training workspace')
                items = files[slot]
            else:
                items = {} if slot == 'inputs' else files.copy()
                items['inputs.tar.gz'] = archive
            n = size = 0
            for path, sha in sorted(items.items()):
                info = verify(root, path, sha)
                check(not strict or rejected or info is not None, 'Missing committed checkpoint at ' + path)
                if info is not None:
                    pending.append((slot, path, info))
                    n += 1
                    size += info[3]
            slots[slot] = dict(files=n, bytes=size, missing=len(items)-n)
        token = hashlib.sha256(json.dumps([launch, seed, markers, pending]).encode()).hexdigest()
        if commit is not None:
            check(commit == token, 'Stale preview, preview again')
        idle(roots)
        for slot, path, info in markers + pending:
            with parent(roots[slot], path) as (fd, leaf, _):
                check(identity(fd, leaf) == info, 'Changed during verification')
        if commit is not None:
            for slot, path, info in pending:
                idle(roots)
                for owner, marker, old in markers:
                    with parent(roots[owner], marker) as (m, name, _):
                        check(identity(m, name) == old, 'Terminal marker changed')
                with parent(roots[slot], path) as (fd, leaf, _):
                    check(identity(fd, leaf) == info, 'Changed before unlink')
                    os.unlink(leaf, dir_fd=fd)
        print(json.dumps(dict(launch=launch, seed=seed, token=token, committed=commit is not None,
                             slots=slots, total_bytes=sum(s['bytes'] for s in slots.values()))))
'''
