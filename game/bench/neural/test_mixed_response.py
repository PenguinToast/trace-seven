"""CPU checks of the mixed response recipe, accepted assignments and restart identity."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from time import perf_counter
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mixed_response as mixed
from mixed_response import base, mix, trial
from response_plan import canonical, digest


class MixedResponseTests(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.exe = self.root/'actor'
        self.exe.write_bytes(b'parse only')
        self.pins = {}
        workloads = {}
        for name in ('a0', 'a1', 'b0', 'b1'):
            raw = name.encode()
            (self.root/(name+'.pt')).write_bytes(raw)
            self.pins[name] = dict(checkpoint=digest(raw))
            if name in ('a0', 'b1'):
                (self.root/(name+'.json')).write_bytes(raw)
                workloads[name] = dict(full=digest(raw), smoke=digest(raw+b'smoke'))
        self.spec = dict(pins=workloads)
        self.enterContext(patch.object(base.plan, 'parents', return_value=self.pins))
        self.enterContext(patch.object(base, 'STUDY', digest(canonical(self.spec))))
        self.enterContext(patch.object(base, 'LINUX', digest(self.exe.read_bytes())))

    def bound(self, origin='a0', replicate=0, smoke=False):
        return mixed.assignment(self.spec, origin, replicate, smoke, folder=self.root)

    def test_two_pass_schedule_uses_unchanged_specialist_flags_and_starts(self):
        parsed = []

        def capture(args, *, specialists):
            parsed.append((vars(args), specialists))
            specialists.index = specialists.binding['updates']
            specialists.previous = digest(b'tip')

        with patch.object(base.native, 'run', capture):
            for origin in ('a0', 'b1'):
                for module, rival in ((base, 'a1'), (base, 'b0'), (mixed, 0), (mixed, 1)):
                    module.run(self.root, self.spec, origin, rival, self.root/'trial', self.exe)
                fixed, other, zero, one = parsed[-4:]
                args = fixed[0]
                self.assertEqual(args, other[0])
                self.assertEqual((args['iterations'], args['epochs'], args['carry_adam']), (40, 2, True))
                self.assertTrue(args['stream_audit'] and args['joint_recovery'] and args['repair_mismatches'])
                for rep, (flags, controller) in enumerate((zero, one)):
                    self.assertEqual(flags, args)
                    self.assertIs(type(controller), mixed.MixedResponse)
                    self.assertEqual(controller.binding, dict(
                        fixed[1].binding, second_runner=other[1].binding['runner'], replicate=rep,
                        schedule_sha256=mix.schedule_hash(args['seed'], rep)))
                self.assertIs(type(fixed[1]), base.Response)
        with self.assertRaises(ValueError):
            self.bound(replicate=False)

    def test_mixed_update_checks_accepted_tapes_before_corp_only_ppo(self):
        binding = self.bound(smoke=True)
        controller = mixed.MixedResponse(self.root/'a1.pt', binding, None)
        learner = SimpleNamespace(spec=dict(profile='test'))
        controller.agents = dict(corp=(learner, object(), object()))
        controller.args = SimpleNamespace(output=self.root)
        controller.library = object()
        controller.index = controller.active = 0
        controller.rounds = [{}]
        controller.boundary = SimpleNamespace(snapshot=Mock(return_value=dict(audit={})), sync=None, source='a0')
        mask = mix.assignment(binding['seed'], 0, 0, games=2)
        tapes = [SimpleNamespace(rotation=(i, side, side == 'runner'), mixed_runner=mask[i])
                 for i in range(2) for side in ('corp', 'runner')]
        results = [dict(winner='corp'), dict(winner='runner')]
        sim = SimpleNamespace(trace=[[2], [1]])
        groups = dict(corp=[1, 2], runner=[3, 4])
        proof = dict(decisions=dict(corp=7, runner=11), rollout_sha256='r', behavior_sha256='b')
        with patch.object(trial, 'GAMES', 2), patch.object(trial, 'partition', return_value=(groups, proof)), \
                patch.object(trial, 'learn', return_value={}) as learn, \
                patch.object(trial.native, 'save') as save, patch.object(trial, 'digest', return_value=digest(b'tip')):
            tapes[2].mixed_runner = mask[0]
            with self.assertRaisesRegex(ValueError, 'rival'):
                controller.update(0, None, results, tapes, sim, {}, perf_counter())
            learn.assert_not_called()
            save.assert_not_called()
            tapes[2].mixed_runner = mask[1]
            controller.update(0, None, results, tapes, sim, {}, perf_counter())
        learn.assert_called_once_with(controller.args, controller.library, controller.agents['corp'], groups['corp'], 7)
        record = json.loads((self.root/'0000.response.json').read_bytes())
        self.assertEqual(record['proof'], dict(proof, mask_sha256=digest(canonical(mask))))
        self.assertEqual(record['chain'], base.commitment(binding['parent'], binding['parent'], 0,
                                                          binding, record['proof'], {}, sim.trace))
        self.assertEqual(save.call_args.kwargs['response_chain'], record['chain'])

    def test_resume_requires_both_pins_mask_and_matching_checkpoint_metadata(self):
        bound = self.bound()
        i = 22
        mask = mix.assignment(bound['seed'], i, 0)
        proof = dict(mask_sha256=digest(canonical(mask)))
        meta = dict(response=bound, specialist='corp', teacher_free=True, proof=proof,
                    response_chain=digest(b'chain'), resume=dict(next_iteration=i+1))
        checkpoint = self.root/'0022.pt'
        torch.save(dict(metadata=meta), checkpoint)
        pin = digest(checkpoint.read_bytes())
        receipt = self.root/'0022.response.json'
        row = dict(binding=bound, index=i, checkpoint=pin, chain=meta['response_chain'], proof=proof)

        def restart(data, rep=0):
            raw = canonical(data)
            receipt.write_bytes(raw)
            return mixed.resume(self.root, self.spec, 'a0', rep, receipt, digest(raw))

        self.assertEqual(restart(row), (checkpoint, pin))
        with self.assertRaisesRegex(ValueError, 'assignment'):
            restart(row, rep=1)
        for changed in (dict(second_runner=digest(b'other')), dict(runner=bound['second_runner']),
                        dict(schedule_sha256=digest(b'new mask')), dict(replicate=False)):
            with self.assertRaisesRegex(ValueError, 'assignment'):
                restart(dict(row, binding=dict(bound, **changed)))
        with self.assertRaisesRegex(ValueError, 'assignment'):
            restart(dict(row, proof=dict(mask_sha256=digest(canonical(tuple(1-x for x in mask))))))
        with self.assertRaisesRegex(ValueError, 'Mismatched'):
            restart(dict(row, chain=digest(b'other')))
        with self.assertRaisesRegex(ValueError, 'segment'):
            restart(dict(row, index=39))
        checkpoint.write_bytes(b'wrong')
        with self.assertRaisesRegex(ValueError, 'checkpoint'):
            restart(row)


if __name__ == '__main__':
    unittest.main()
