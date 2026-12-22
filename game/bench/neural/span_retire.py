"""Prune only unscored E542 weights covered by a verified sparse generation.

The operator calls command() after a full R2 readback, archive and ledger
validation and atomic local installation. The worker must reproduce that
exact manifest from local marker bytes. Keep immutable tapes, both tips,
the measured midpoint and the common parent. No recursive deletion.
"""
import inspect
import re
import shlex


def retire(job, count, terminal, pin):
    """Self-contained worker body for the hash-checked window loader."""
    from hashlib import sha256
    import os
    from pathlib import Path
    import tempfile
    if job['name'] in ('traverse-a', 'traverse-b'):
        import traverse_window as span
    elif job['name'] in ('advance-a', 'advance-b'):
        import advance_window as span
    elif job['name'] in ('voyage-a', 'voyage-b'):
        import voyage_window as span
    elif job['name'] in ('summit-a', 'summit-b'):
        import summit_window as span
    elif job['name'] in ('ascent-a', 'ascent-b'):
        import ascent_window as span
    elif job['name'] in ('reach-a', 'reach-b'):
        import reach_window as span
    elif job['name'] in ('grow-a', 'grow-b'):
        import grow_window as span
    elif job['name'] in ('sustain-a', 'sustain-b'):
        import sustain_window as span
    elif job['name'] in ('sweep-a', 'sweep-b'):
        import sweep_window as span
    elif job['name'] in ('cache-a', 'cache-b'):
        import cache_window as span
    elif job['name'] in ('credit-a', 'credit-b'):
        import credit_window as span
    elif job['name'] in ('stride-a', 'stride-b'):
        import stride_window as span
    elif job['name'] in ('relay-a', 'relay-b'):
        import relay_window as span
    elif job['name'] in ('circuit-a', 'circuit-b'):
        import circuit_window as span
    else:
        import span_window as span
    from checkpoint_window import digest, regular, require

    root = Path(span._scope(job, span.ROUNDS))
    job_sha = sha256(span.encode(job)).hexdigest()
    require(type(count) is int and 1 <= count <= 2*span.ROUNDS and type(terminal) is bool
            and (not terminal or count == 2*span.ROUNDS), 'Wrong retirement count')

    def sync():
        fd = os.open(root, os.O_DIRECTORY | os.O_RDONLY)
        try:
            os.fsync(fd)
        finally:
            os.close(fd)

    with span.locked(root):
        prefix = span._committed(root, count, rounds=span.ROUNDS, mid=span.MID)
        expected = dict(prefix, version=2, job_sha256=job_sha, terminal=terminal)
        require(sha256(span.encode(expected)).hexdigest() == pin, 'Unverified span prefix')
        saved = span._frontier(root, job_sha, count, span.ROUNDS, span.MID,
                               span._receipt(root, 'window.json'), span._receipt(root, 'retired.span'))
        prior = saved['omitted'] if saved else {}
        require(prior.items() <= prefix['omitted'].items(), 'Regressed span omission')
        targets = []
        total = 0
        for stem in prefix['markers']:
            key = stem+'.pt'
            path = root/key
            if not os.path.lexists(path):
                require(key in prior, 'Unexpected missing local checkpoint')
                continue
            marker = regular(root/(stem+'.ready.json')).read_bytes()
            require(sha256(marker).hexdigest() == prefix['markers'][stem], 'Changed marker')
            import json
            actual = digest(path)
            require(actual == json.loads(marker)['files']['.pt'], 'Changed local checkpoint')
            if key in prefix['omitted']:
                stat = path.stat()
                require(actual == prefix['omitted'][key] and stat.st_nlink == 1, 'Unsafe retirement')
                targets.append((path, stat))
                total += stat.st_size

        # Publish authorization before the first unlink. A crash can leave
        # some verified originals present. A subsequent freeze checks them.
        data = span.encode(dict(expected, terminal=False))
        if span._receipt(root, 'retired.span') != data:
            with tempfile.NamedTemporaryFile(dir=root, suffix='.partial', delete=False) as tmp:
                tmp.write(data)
                tmp.flush()
                os.fsync(tmp.fileno())
            os.replace(tmp.name, root/'retired.span')
            sync()
        for path, original in targets:
            current = regular(path).stat()
            require(os.path.samestat(original, current) and original.st_size == current.st_size
                    and original.st_mtime_ns == current.st_mtime_ns and current.st_nlink == 1,
                    'Changed retirement target')
            path.unlink()
        sync()
        require(not any(os.path.lexists(p) for p, _ in targets), 'Incomplete retirement')
        return dict(count=count, files=len(targets), bytes=total)


def command(job, item, pin):
    import cloud_queue
    from cloud_train import digest
    job.check(item)
    if (not cloud_queue.span_job(job.spec) or not re.fullmatch('[a-f0-9]{64}', pin)
            or job.index not in (0, 1) or job.slot != job.index):
        raise ValueError('Unexpected span retirement request')
    program = cloud_queue.window_loader(job.spec) + inspect.getsource(retire) + f"""
path = Path('jobs.json')
if path.is_symlink() or hashlib.sha256(path.read_bytes()).hexdigest() != {digest(job.folder.parent/'jobs.json')!r}:
    raise ValueError('Wrong worker jobs')
job = json.loads(path.read_bytes())['jobs'][{job.index!r}]
if job != {job.spec!r}:
    raise ValueError('Wrong worker assignment')
print(json.dumps(retire(job, {item.metadata['count']!r}, {item.terminal!r}, {pin!r})))
"""
    return 'cd '+shlex.quote(job.directory)+' && '+shlex.join(['python', '-IBc', program])
