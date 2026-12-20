"""Frozen two-Scratch challenger for the E673 CPU panel. No changes to reference files."""
from hashlib import sha256
from io import BytesIO
from pathlib import Path
import sys
from unittest.mock import patch

import torch


def definition(schema, hashes, past):
    from controls import ensemble_identity
    identity = ensemble_identity('logits', *hashes, past)
    if schema.get('profile') != 'manual-compact-9-pass' or schema['version'] != 2:
        raise ValueError('Expected compact v2 Scratch')
    code = Path(__file__).read_bytes().replace(b'\r\n', b'\n')
    return dict(schema=schema, adapter=sha256(code).hexdigest(), **identity)


def load_pair(path, paths, past, spec, device, load):
    from ensemble import Ensemble
    data = torch.load(path, weights_only=True, map_location='cpu')
    raw = [p.read_bytes() for p in paths]
    if data != definition(data['schema'], [sha256(b).hexdigest() for b in raw], past):
        raise ValueError('Changed ensemble manifest or member')
    nets = []
    for b in raw:
        net, checkpoint = load(BytesIO(b), spec, device)
        metadata = checkpoint['metadata']
        if (checkpoint['schema'] != data['schema'] or metadata['teacher_free'] is not True
                or metadata.get('specialist') or net.device.type != 'cpu'):
            raise ValueError('Expected a shared teacher-free CPU policy')
        nets.append(net)
    pair = Ensemble(*nets, data['ensemble']['method'], .6)
    # train.py checks layout options against the primary policy before evaluation.
    if nets[0].config != nets[1].config:
        raise ValueError('Incompatible policy layouts')
    pair.config = nets[0].config
    return pair, checkpoint


def worker(paths, argv):
    sys.path.insert(0, str(Path('bench/neural').resolve()))
    import panel
    import train
    from ensemble import Ensemble
    args = panel.arguments(argv)
    if (args.confirm or args.overlap_past or args.ensemble or not args.compact or not args.control_cache
            or args.deals not in ('seat-e638-a-dev', 'seat-e638-b-dev')
            or not args.sample or args.temperature != .6 or not args.deterministic
            or torch.cuda.is_available() or Path.cwd().name != 'reference-e673'):
        raise ValueError('Expected E638 CPU development only')
    past = panel.digest(args.past)
    load, play = train.load, train.play

    def paired(path, spec, device):
        if path == args.checkpoint:
            return load_pair(path, paths, past, spec, device, load)
        if path != args.past:
            raise ValueError('Unexpected opponent')
        return load(path, spec, device)

    def live(settings, jobs, networks, *a, **kw):
        net = networks['net']
        if (settings['pool'] != 'dev' or not isinstance(net, Ensemble) or len(jobs) != 288
                or any((j['corp'] == 'net') == (j['runner'] == 'net') for j in jobs)
                or any({j['index'] for j in jobs if j[s] == 'net'} != set(range(144))
                       for s in ('corp', 'runner'))):
            raise ValueError('Expected exactly the challenger games and no controls')
        output = play(settings, jobs, networks, *a, **kw)
        train.report(disagreement=net.disagreement())
        return output

    with patch.object(train, 'load', paired), patch.object(train, 'play', live):
        return panel.run(args)


if __name__ == '__main__':
    raise SystemExit(worker(list(map(Path, sys.argv[1:3])), sys.argv[3:]))
