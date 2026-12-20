"""Exercise the operator checks without loading any checkpoint or launching a worker."""
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import interaction_overlay as overlay


class InteractionOverlay(unittest.TestCase):
    def test_checkpoint_config_matches_assignment_and_ancestry(self):
        worker = {}
        exec('def check(spec, config, metadata):\n'+overlay.CHECKPOINT, worker)
        check = worker['check']
        spec = dict(version=2, profile='manual-compact-9-pass')
        parent = dict(width=192, depth=3, mechanics=True)
        fork = dict(parent, interaction_gain=1.0)
        ordinary = dict(teacher_free=True, warm_rate=dict(shared=True, diagonal=False))
        active = dict(teacher_free=True, warm_rate=dict(shared=True, diagonal=True))
        check(spec, parent, {})  # E475 parent has no new assignment.
        check(spec, parent, ordinary)
        check(spec, fork, active)
        for config, meta in ((fork, {}), (fork, ordinary), (parent, active),
                             (dict(fork, width=256), active), (dict(fork, interaction_gain=True), active),
                             (fork, dict(active, teacher_free=False)),
                             (fork, dict(active, warm_rate=dict(shared=False, diagonal=True)))):
            with self.assertRaisesRegex(ValueError, 'interaction checkpoint'):
                check(spec, config, meta)
        with self.assertRaisesRegex(ValueError, 'interaction checkpoint'):
            check(dict(spec, profile='manual-compact-8-pass'), fork, active)

    def test_receipt_follows_live_model_on_credited_row(self):
        worker = dict(require=overlay.require)
        exec(overlay.RECEIPT, worker)
        model = SimpleNamespace(interaction=None, grouped_architecture=lambda: True)
        record = dict(shared=True, diagonal=False)
        worker.update(warm_rate=SimpleNamespace(interaction=worker['interaction']), model=model,
                      warm=record, prepared=(None, None, None, None, 42, {}))
        row = """def credited():
        sequences, masks, digest, behavior, decisions, clock_info = prepared
        return dict(behavior_sha256='old', **clock_info)
"""
        exec(overlay._native(row), worker)
        self.assertEqual(worker['credited'](), dict(behavior_sha256='old',
                                                    interaction=dict(enabled=False, gain=0.0)))
        record['diagonal'] = True
        with self.assertRaisesRegex(ValueError, 'Wrong interaction'):
            worker['credited']()
        model.interaction = SimpleNamespace(gain=1.0)
        self.assertEqual(worker['credited']()['interaction'], dict(enabled=True, gain=1.0))
        model.interaction.gain = .5
        with self.assertRaisesRegex(ValueError, 'Wrong interaction'):
            worker['credited']()
        with self.assertRaisesRegex(ValueError, 'insertion point'):
            overlay._native(row+row)

    def test_refuse_changed_sealed_model_before_transform(self):
        class Changed:
            def __truediv__(self, name):
                return SimpleNamespace(read_bytes=lambda: b'changed')

        with self.assertRaisesRegex(ValueError, 'Changed E763 learner model.py'):
            overlay.changed_scripts(Changed())

    def test_extend_only_after_parent_validation_and_never_again_on_resume(self):
        source = """from shared_rule import require

def restore(model, opt, state, args, record):
    if args.resume:
        require(True,
               'Wrong shared restart')
        return
    names = _names(model, opt)
    _optimizer(state, model, opt, names, True)
"""
        calls = []

        def append(model, opt, gain):
            calls.append('append')
            model.interaction = SimpleNamespace(gain=gain)

        def verify(state, *args):
            overlay.require(state['valid'], 'invalid parent')
            calls.append('verified')

        scope = dict(_optimizer=verify, _names=lambda net, opt: [['p']])
        modules = dict(interaction_adam=SimpleNamespace(append_interaction=append),
                       interaction_rule=SimpleNamespace(require=overlay.require))
        with patch.dict(sys.modules, modules):
            exec(overlay._warm(source), scope)
            model = SimpleNamespace(interaction=None, grouped_architecture=lambda: True,
                                    named_parameters=lambda: [('p', 1)])
            opt = SimpleNamespace(state_dict=lambda: dict(param_groups=[{}]))
            args = SimpleNamespace(resume=False)
            state = dict(model=dict(p=1), valid=False, optimizer=opt.state_dict())
            record = dict(shared=True, diagonal=True)
            with self.assertRaisesRegex(ValueError, 'invalid parent'):
                scope['restore'](model, opt, state, args, record)
            self.assertEqual(calls, [])
            state['valid'] = True
            scope['restore'](model, opt, state, args, record)
            args.resume = True
            scope['restore'](model, opt, state, args, record)
            self.assertEqual(calls, ['verified', 'append', 'verified'])
            state['optimizer']['param_groups'].append({})
            with self.assertRaisesRegex(ValueError, 'parameter order'):
                scope['restore'](model, opt, state, args, record)


if __name__ == '__main__':
    unittest.main()
