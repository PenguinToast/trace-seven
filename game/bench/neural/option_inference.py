"""E1302. Run the frozen E1301 heads in a single readback on new training deals.

Use option_inference.py 2 and option_inference.py reset on the CPU in
operator game/ with CUDA hidden. Keep actual manager and executor choices,
no optimization. Check all four options, including the ones not taken.
"""
from argparse import ArgumentParser
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
from random import Random
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import option_batch as packet
import option_play as pilot
from option_policy import PLANS
from span_window import _bind


PILOT = '47deddcf5493414419cbfacf2f21b684fd8310af3a13bc91636ae9d1594071ac'
N = 32


def load(root, mode):
    directory = root/'options-e1300-b1'
    report = json.loads(pilot.checked(directory/'report.json', PILOT))
    for name, digest in report['modules'].items():
        # The E1301 modules were recorded with LF. Windows checkout can
        # materialize the very same Git blobs with CRLF.
        raw = Path(__file__).with_name(name).read_bytes()
        require(sha256(raw.replace(b'\r\n', b'\n')).hexdigest() == digest,
                'Changed plan implementation')
    for name, digest in report['evidence'].items():
        pilot.checked(directory/name, digest)
    name = f'head-{mode}.pt'
    data = torch.load(BytesIO(pilot.checked(directory/name, report['evidence'][name])),
                      map_location='cpu', weights_only=True)
    require(data['parent'] == report['learner'] == list(pilot.observers(root, 3))[-1][1]
            and data['blocks'] == report['blocks'] == 3 and data['mode'] == mode
            and report['actor'] == pilot.ACTOR and report['torch'] == str(torch.__version__)
            and all(s['step'].item() == 24 for s in data['optimizer']['state'].values()),
            'Changed training history')
    head, _ = pilot.create()
    head.load_state_dict(data['model'])
    return head.eval().requires_grad_(False)


class Packed(pilot.Seats):
    def __init__(self, *args):
        super().__init__(*args)
        self.manager_distance = self.opening_distance = self.second_distance = 0.
        self.plans = self.following = self.volume = self.original = 0

    def decide(self, games, turns, features):
        # Test the device-to-host boundary on CPU. Keep the real outputs for
        # the decisions. Compare each alternative with the ordinary training
        # readout, making no additional random draws.
        n, width = features['logits'].shape
        full = packet.pack(self.head, **features)
        data = packet.crop(full, n, width)
        self.volume += 4 * (data.numel() + n*width)
        self.original += 4 * n * (width+1)
        logp = data[:, 1:1+PLANS].log_softmax(1)
        picked = [self.clocks[i].decide(t, row) for i, t, row in zip(games, turns, logp.numpy(), strict=True)]
        option, first, old, plan = map(torch.tensor, zip(*picked, strict=True))
        z, v, _, before = packet.select(data, option)
        alternatives = []
        for k in range(PLANS):
            ids = torch.full_like(option, k)
            observed = packet.select(data, ids)
            expected = self.head(**features, option=ids)
            require(all(torch.equal(x, y) for x, y in zip(observed, expected, strict=True)),
                    'Packed executor mismatch')
            alternatives.append(observed[0].softmax(1))
        p = torch.stack(alternatives, dim=1)
        uniform = p.mean(1)
        weighted = (p * logp.exp()[:, :, None]).sum(1)
        second = torch.tensor([t > self.clocks[i].clock.anchor for i, t in zip(games, turns, strict=True)])
        self.plans += int(first.sum())
        self.following += int(second.sum())
        self.manager_distance += float((logp[first].exp()-1/PLANS).abs().sum())/2
        self.opening_distance += float((weighted[first]-uniform[first]).abs().sum())/2
        self.second_distance += float((z[second].softmax(1)-uniform[second]).abs().sum())/2
        return z, dict(**features, option=option, plan=plan, boundary=first, old_manager_logp=old,
                       value=v, manager_value=before, turn=torch.tensor(turns))


def run(mode):
    root = Path('.neural').absolute()
    require(root.resolve(strict=True) == root and os.environ.get('CUDA_VISIBLE_DEVICES') == '-1'
            and not torch.cuda.is_available() and os.environ.get('TRACE7_WIRE_LISTS', '0') != '1',
            'CPU only')
    torch.manual_seed(1302)
    torch.use_deterministic_algorithms(True)
    torch.set_num_threads(3)
    os.environ['TRACE7_POLICY_THREADS'] = '2'
    net = list(pilot.policies(root, 3))[-1]
    head = load(root, mode)
    where, files, _ = pilot.registration(root, 3)
    work = json.loads(pilot.checked(where/'work.json', files['work.json']))
    indices = [i for i in range(430) if i%3]
    Random('E1300/registrations').shuffle(indices)
    work.update(seed='E1302/3', games=N, parallel=N,
                pairs=[work['pairs'][i] for i in indices[48:48+N]])
    dest = root/f'options-e1302-{mode}'
    path = dest/'work.json'
    if os.path.lexists(dest):
        require(dest.resolve(strict=True) == dest and set(dest.iterdir()) == {path}
                and not path.is_symlink() and json.loads(path.read_bytes()) == work,
                'Refuse to replace an earlier result')
    else:
        dest.mkdir()
        pilot.save(path, work)
    pilot.checked(pilot.source.EXE, pilot.ACTOR)
    play = torch.no_grad()(_bind(pilot.rollout.__wrapped__, Seats=Packed))
    (actor,), evidence = play(path, net, {mode: head}, False)
    pilot.checked(pilot.source.EXE, pilot.ACTOR)
    rows, counts = actor.credited(evidence['ends'])
    scores = pilot.verify(head, rows)
    require(counts['plans'] == actor.plans and actor.following > 0, 'No held plan')
    pilot.save(dest/'accepted.json', evidence)
    result = dict(pilot=PILOT, mode=mode, **counts, **scores, wins=evidence['wins'], games=N,
                  manager_tv=actor.manager_distance/actor.plans,
                  opening_tv=actor.opening_distance/actor.plans, second=actor.following,
                  second_tv=actor.second_distance/actor.following,
                  ordinary_bytes=actor.original, packed_bytes=actor.volume,
                  evidence={p.name: sha256(p.read_bytes()).hexdigest() for p in dest.iterdir()})
    pilot.save(dest/'report.json', result)
    print(json.dumps(result), sha256((dest/'report.json').read_bytes()).hexdigest())


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('mode', choices=('2', pilot.RESET))
    args = cli.parse_args()
    run(2 if args.mode == '2' else pilot.RESET)
