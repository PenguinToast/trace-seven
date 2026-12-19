"""E406. E349's overlapping learners with three ordered PPO reductions.

Keep the 'menu' wire label for the paired treatment. E364 stages and checks
the dense links once per update. E388 and E300 operate inside the same epoch.
The three independent coverage counters must agree for every pass. Nothing
is installed on the actor, or on either process in the control arm.
"""
from contextlib import contextmanager
import io
import json
from pathlib import Path
import subprocess
import sys
import unittest
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import link_trial
from overlap_menu import require
import overlap_menu as trial


PROOF = dict(experiment='E406', device='cuda', links=link_trial.PROOF, menu='fp32',
             catalogue='fp32', position_bits=18, dummy_rows=128, catalogue_cases=4)


@contextmanager
def combined(net, staged_links, menu_reads):
    import catalogue_bags
    # The first two contexts each guard against a pre-existing menu override.
    with staged_links(net) as links, catalogue_bags.catalogue_reads(net) as bags, menu_reads(net) as menus:
        yield menus
    # catalogue_reads combines board and action counts only at context exit.
    require(links == bags == menus, 'Ordered link, catalogue and menu coverage differ')


def child(original, folder, slot, smoke):
    menus = trial.menu.menu_reads

    def activate(*args):
        # E364 has installed its staged link epoch here. E349 retains
        # ownership of the full native epoch and its post-pass validation.
        links = trial.menu.menu_reads
        require(links is not menus, 'Missing staged link hook')
        with patch.object(trial.menu, 'menu_reads', lambda net: combined(net, links, menus)):
            return original(*args)

    if folder.parent.name == 'control':
        return original(folder, slot, smoke)
    link_trial.child(activate, folder, slot, smoke)


def prove(device):
    """Run the original link and catalogue checks, plus a mixed pointer case."""
    import torch
    import link_reduce
    import test_catalogue_bags as cases
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    counts = link_reduce.prove(device)
    require(counts == {k: PROOF['links'][k] for k in ('ordered', 'fallback')}, 'Missing link preflight')
    log = io.StringIO()
    with patch.object(cases, 'DEVICE', device):
        suite = unittest.defaultTestLoader.loadTestsFromTestCase(cases.CatalogueBags)
        result = unittest.TextTestRunner(stream=log).run(suite)
    require(result.wasSuccessful() and result.testsRun == PROOF['catalogue_cases'] and not result.skipped,
            'Catalogue parity failed ' + log.getvalue()[-1400:])

    # Strided upstream gradients, repeated slots, nulls, and a shared
    # address where merging channels before finishing each sum loses bits.
    gen = torch.Generator().manual_seed(406)
    pieces = torch.randn(9, 112, 192, generator=gen).to(device).requires_grad_()
    indices = torch.randint(0, 113, (2, 9, 37), generator=gen)
    indices[:, 0] = 0
    indices[:, 1, :4] = 112
    upstream = torch.randn(2, 9, 37, 384, generator=gen)
    upstream[:, 1, :, 0] = 0
    upstream[0, 1, :4, 0] = torch.tensor([2.**25, 1., -2.**25, 3.])
    upstream[1, 1, :4, 0] = torch.tensor([1., 2., 3., 4.])
    grads = upstream.to(device)[..., ::2].unbind()
    src, dst = indices.to(device)
    padded = torch.nn.functional.pad(pieces, (0, 0, 1, 0))
    expected = tuple(padded.gather(1, idx[..., None].expand(-1, -1, 192)) for idx in (src, dst))
    actual = trial.menu.pair(pieces, src, dst)
    reference, = torch.autograd.grad(expected, pieces, grads)
    candidate, = torch.autograd.grad(actual, pieces, grads)
    require(all(torch.equal(a, b) for a, b in zip(expected, actual, strict=True))
            and torch.equal(reference, candidate), 'Menu parity failed')
    return dict(PROOF, device=device, links=dict(PROOF['links'], device=device))


def main():
    if '--child' in sys.argv:
        original = trial.child
        with patch.object(trial, 'child', lambda *args: child(original, *args)):
            trial.main()
        return
    if sys.argv[1:] in (['--prove', 'cpu'], ['--prove', 'cuda']):
        print(json.dumps(prove(sys.argv[2])))
        return
    # Exit the preflight process before the two measured workers allocate.
    device = 'cpu' if '--cpu-smoke' in sys.argv else 'cuda'
    result = subprocess.run([sys.executable, '-B', __file__, '--prove', device],
                            text=True, stdout=subprocess.PIPE, check=True, timeout=180)
    proof = json.loads(result.stdout)
    require(proof['device'] == device and (device == 'cpu' or proof == PROOF), 'Unexpected device proof')
    print(json.dumps(proof), flush=True)
    with patch.object(trial, '__file__', __file__):
        trial.main()


if __name__ == '__main__':
    main()
