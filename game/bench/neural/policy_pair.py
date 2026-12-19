"""E440. Locally export two teacher-free compact 9 inference triples from E398.

From game/ with Bun on PATH: python -B bench/neural/policy_pair.py
Only trusted local code and the exact pinned E398 source package run. Checkpoint
ZIPs from the training worker are never unpickled. Only the exported local
artifacts are reloaded. No optimizer slots or trained auxiliary heads leave here.
"""
import argparse
from base64 import b64decode
from hashlib import file_digest, sha256
from io import BytesIO
import json
from math import prod
import os
from pathlib import Path
import subprocess
import sys
import tarfile
from tempfile import TemporaryDirectory
from zipfile import ZipFile

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import policy_drift as drift
import policy_pair_worker as worker
from policy_pair_worker import require


PACKAGE = '1bf94447da336498a521e1986a9696bf6260cccab1ff778a3b95a561a7d0609e'
SCHEMA = 'bafdcfb50aa04d7fc2e2412ea5b6d7ace7797c7c98c36e3fa5e70667917df06d'
# Separate simulator inputs. Each stream advances through its own legal menus
# using a deterministic index, independently of the model being checked.
SAMPLE = """
import {play, setup} from './sim.ts'
const start = setup({pool:'dev', seed:'policy-pair-e440-parity', manual:true, headless:true,
                     version:2, profiles:{net:'manual-compact-9-pass'}})
let state = 440
const sample = []
for (const index of [0, 39, 78, 117]) {
  const stream = play(start,{index,corp:'net',runner:'net'},6000)
  const tracks = {corp:[], runner:[]}
  let turn = stream.next()
  while (!turn.done && Math.min(tracks.corp.length, tracks.runner.length)<24) {
    const {side,row} = turn.value
    if (tracks[side].length<24) tracks[side].push(row.toString('base64'))
    state = (Math.imul(1664525, state) + 1013904223)>>>0
    turn = stream.next(state % row.readUInt16LE(2))
  }
  sample.push(tracks.corp, tracks.runner)
}
console.log(JSON.stringify(sample))
"""


def frozen_source(root, temp):
    """Materialize only the original TS, data and Python source tree."""
    target = temp/worker.SOURCE
    with (root/drift.SOURCE/'inputs.tar.gz').open('rb') as package:
        require(file_digest(package, 'sha256').hexdigest() == PACKAGE, 'Changed E398 input package')
        package.seek(0)
        with tarfile.open(fileobj=package, mode='r:gz') as contents:
            for member in contents:
                if not member.name.startswith(worker.SOURCE.as_posix()+'/'):
                    continue
                path = temp/member.name
                require(member.isfile() and member.size < 4 << 20 and path.resolve().is_relative_to(target.resolve()),
                        'Unexpected E398 source member')
                path.parent.mkdir(exist_ok=True, parents=True)
                with path.open('xb') as out:
                    out.write(contents.extractfile(member).read())
    require(worker.source_hash(target) == worker.FROZEN, 'Incomplete evaluation package')
    return target/'bench/neural'


def parity_inputs(folder):
    raw = subprocess.check_output(['bun', '--no-install', '--no-env-file', '--eval', SAMPLE], cwd=folder)
    tracks = [[b64decode(frame, validate=True) for frame in track] for track in json.loads(raw)]
    require(len(tracks) == 8 and all(len(t) == 24 for t in tracks)
            and sha256(b''.join(frame for t in tracks for frame in t)).hexdigest() == worker.PARITY,
            'Changed compact 9 CPU inputs')
    return [[np.frombuffer(row, dtype='<i2') for row in batch] for batch in zip(*tracks, strict=True)]


def endpoints(root, name):
    """Read only the two signed endpoints. Keep nonpolicy parameters solely as parity references."""
    path, = (root/drift.SOURCE).glob('attempt-*/'+name+'.tar.gz')
    wanted = {f'.neural/{name}/lane{i}/0039.pt': seed for i, seed in enumerate(drift.ENDPOINTS[name])}
    source, results = {}, {}
    with drift.archive._input(path, source=source) as stream:
        require(source['source_sha256'] == drift.SOURCES[drift.SOURCE][name], 'Wrong E398 archive')
        while wanted:
            entry, _ = drift.archive._header(stream, drift.archive._read(stream, 512))
            require(entry.size <= 64 << 20 and stream.tell()+entry.size <= 3072 << 20, 'Oversized member')
            if entry.name in wanted:
                seed = wanted.pop(entry.name)
                raw = drift.archive._read(stream, entry.size)
                require(sha256(raw).hexdigest() == drift.ENDPOINTS[name][seed], 'Changed endpoint')
                values = drift.policy(raw, 40)
                with ZipFile(BytesIO(raw)) as z:
                    key, = [k for k in z.namelist() if k.endswith('/data.pkl')]
                    for tensor, shape, storage, size, offset in drift.model_layout(z.read(key), 40):
                        if tensor.startswith(drift.SKIP):
                            data = z.read(key.removesuffix('data.pkl')+'data/'+str(storage))
                            require(not offset and len(data) == 4*size == 4*prod(shape), 'Unexpected head layout')
                            values[tensor] = np.frombuffer(data, dtype='<f4').reshape(shape)
                results[seed] = values
            else:
                drift.archive._copy(stream, entry.size)
            require(not any(drift.archive._read(stream, -entry.size % 512)), 'Archive padding')
    return results


def actor_weights(layout, *sources):
    """Uniform mean in FP64, rounded once. Never mix value, belief or mechanics heads."""
    require(len(sources) in (1, 2) and all(s.keys() == layout.keys() for s in sources), 'Wrong model keys')
    tensors = {}
    for key, expected in layout.items():
        arrays = [s[key] for s in sources]
        require(all(x.shape == expected.shape and x.dtype == np.float32 and np.isfinite(x).all() for x in arrays),
                'Changed or nonfinite weights in '+key)
        if key.startswith(drift.SKIP):
            tensors[key] = np.zeros_like(arrays[0])
        else:
            tensors[key] = np.mean(arrays, axis=0, dtype=np.float64).astype(np.float32)
    return tensors


def parity(model, spec, frames, reference, emitted):
    """Compare unmodified auxiliary heads with zeros on eight independent recurrent streams."""
    import torch
    hidden = [torch.zeros(8, worker.CONFIG['width']) for _ in range(2)]
    changed = [False]*3
    with torch.inference_mode():
        for rows in frames:
            inputs = model.batch_rows(rows, 'cpu', spec)
            outputs = []
            for i, net in enumerate((reference, emitted)):
                logits, value, belief, hidden[i], effects = net(*inputs, hidden=hidden[i],
                                                               selected=torch.zeros(8, dtype=torch.long))
                require(torch.isfinite(logits[:, 0]).all() and torch.isfinite(hidden[i]).all(), 'Invalid CPU outputs')
                outputs.append((logits, value, belief, effects))
            require(torch.equal(outputs[0][0], outputs[1][0]) and torch.equal(*hidden), 'Changed logits or GRU state')
            for j, out in enumerate(outputs[1][1:]):
                require(torch.count_nonzero(out) == 0, 'Nonzero inference-only head')
                changed[j] |= not torch.equal(out, outputs[0][j+1])
    require(all(changed), 'Missing auxiliary contrast in CPU check')


def export(model, spec, folder, arm, sources, frames):
    import torch
    reference = model.Policy(spec, **worker.CONFIG).eval()
    require(reference.catalog_hash == drift.CATALOG, 'Changed card features')
    layout = reference.state_dict()
    arrays = actor_weights(layout, *sources.values())
    weights = {k: torch.from_numpy(v) for k, v in arrays.items()}
    if arm == 'mean':
        # Use independent random heads only in the in-memory sensitivity check.
        ref = {k: v if k.startswith(drift.SKIP) else weights[k] for k, v in layout.items()}
    else:
        ref = {k: torch.from_numpy(x.copy()) for k, x in next(iter(sources.values())).items()}
    reference.load_state_dict(ref, strict=True)
    meta = dict(teacher_free=True, inference_only=True, profile=worker.PROFILE, games=40*432,
                update=40, source_seeds=list(sources), source_sha256=[
                    sha for pair in drift.ENDPOINTS.values() for seed, sha in pair.items() if seed in sources],
                zeroed=list(drift.SKIP), arm=arm)
    path = folder/(arm+'.pt')
    # A mixture has no training step or resumable optimizer.
    with path.open('xb') as out:
        torch.save(dict(config=worker.CONFIG, schema=spec, catalog_hash=drift.CATALOG,
                        step=0, model=weights, metadata=meta), out)
    net, saved = model.load(path, spec, 'cpu')
    require(saved['metadata'] == meta and 'optimizer' not in saved
            and all(torch.equal(weights[k], v) for k, v in net.state_dict().items()), 'Export changed on reload')
    parity(model, spec, frames, reference, net.eval())
    return worker.digest(path)


def build(root, output):
    os.environ['CUDA_VISIBLE_DEVICES'] = '-1'
    import torch
    torch.set_num_threads(1)
    torch.manual_seed(440)
    output.mkdir(parents=True, exist_ok=False)
    result = {}
    with TemporaryDirectory(dir=output) as temp:
        folder = frozen_source(root, Path(temp).resolve())
        sys.path.insert(0, str(folder))
        import model
        require(Path(model.__file__).resolve() == folder/'model.py', 'Expected frozen evaluation model')
        spec = dict(model.schema(2, 'bun'), profile=worker.PROFILE)
        require(sha256(json.dumps(spec, sort_keys=True, separators=(',', ':')).encode()).hexdigest() == SCHEMA,
                'Changed v9 schema')
        frames = parity_inputs(folder)
        for pair, seeds in worker.SEEDS.items():
            source = 'curve-'+pair[-1]
            candidates = endpoints(root, source)
            destination = output/pair
            destination.mkdir()
            digests = {}
            for arm, keys in zip(worker.ARMS, (seeds[:1], seeds[1:], seeds), strict=True):
                selected = {seed: candidates[seed] for seed in keys}
                digests[arm] = export(model, spec, destination, arm, selected, frames)
            info = dict(pair=pair, seeds=seeds, digests=digests, source=worker.FROZEN, update=40,
                        profile=worker.PROFILE, config=worker.CONFIG, inference_only=True, teacher_free=True,
                        parity_inputs=worker.PARITY, schema=SCHEMA, catalog=drift.CATALOG,
                        archive=drift.SOURCES[drift.SOURCE][source], endpoints=drift.ENDPOINTS[source])
            manifest = destination/'manifest.json'
            manifest.write_bytes(json.dumps(info, indent=2, allow_nan=False).encode())
            result[pair] = worker.digest(manifest)
    return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--root', type=Path, default=Path('.neural'))
    parser.add_argument('--output', type=Path, default=worker.MODELS)
    args = parser.parse_args()
    print(json.dumps(build(args.root, args.output), indent=2))
