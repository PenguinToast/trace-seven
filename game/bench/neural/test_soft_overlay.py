"""Exercise the E484 splice without requiring the operator's archived inputs."""
from hashlib import sha256
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import soft_overlay as soft


def digest(data):
    return sha256(data).hexdigest()


class SoftOverlayTest(unittest.TestCase):
    def sources(self, name, old, donor, expected):
        for table, data in ((soft.ORIGINAL, old), (soft._DONOR, donor), (soft.SCRIPTS, expected)):
            self.enterContext(patch.dict(table, {name: digest(data.encode())}))
        self.enterContext(patch.object(Path, 'read_bytes', return_value=donor.replace('\n', '\r\n').encode()))
        self.assertEqual(soft.overlay(name, old.encode()), expected.encode())
        with self.assertRaisesRegex(ValueError, 'original E428'):
            soft.overlay(name, expected.encode())

    def test_retains_utf8_tokenizer_and_ordered_hooks(self):
        old = """tokens = '[+−→]'
class Policy:
    def forward(self, link_bounds=None, memory_credit=None):
        if memory_credit is not None and (True):
            return None
        ordered_hook()
        value = self.value(critic_input).gather(1, side)
        return value


def _check_relation():
    pass
"""
        expected = old.replace('memory_credit=None):', 'memory_credit=None, return_value_logit=False):')
        expected = expected.replace('        if memory_credit', '        if return_value_logit and not training:\n'
                                    '            raise ValueError\n        if memory_credit')
        expected = expected.replace('        value = self.value', '        if return_value_logit:\n'
                                    '            return raw\n        value = self.value')
        donor = expected.replace('ordered_hook()', 'unrelated()').replace('tokens', 'other')
        self.sources('model.py', old, donor, expected)
        duplicate = old + '# link_bounds=None, memory_credit=None):\n'
        with patch.dict(soft.ORIGINAL, {'model.py': digest(duplicate.encode())}), self.assertRaises(ValueError):
            soft.overlay('model.py', duplicate.encode())

    def test_native_guards_cli_metadata_and_resume_keep_old_epoch(self):
        expected = """def _check_critic_loss(args):
    validate(args)
def _check_runner_critic(args):
    pass
def run(args, p):
    _check_critic_loss(args)
    _check_runner_critic(args)
    for key in ('block_sample', 'critic_loss', 'runner_critic'):
        resume(key)
    if hasattr(args, 'critic_loss'):
        record(args.critic_loss)
    runner_critic = getattr(args, 'runner_critic', None)
    ordered.run()
    p.add_argument('--critic-loss')
    p.add_argument('--runner-critic')
    try:
        _check_critic_loss(opt)
        _check_runner_critic(opt)
    except ValueError:
        raise
"""
        old = expected.replace("'critic_loss', ", '').replace('    validate(args)\n', '')
        old = ''.join(line for line in old.splitlines(keepends=True)
                      if 'critic_loss' not in line and '--critic-loss' not in line)
        self.sources('native.py', old, expected.replace('ordered.run()', 'epoch()'), expected)

    def test_only_pinned_base_donor_and_result_are_accepted(self):
        self.assertEqual(set(soft.ORIGINAL), {'model.py', 'learning.py', 'native.py'})
        self.assertEqual(soft.SCRIPTS.keys(), soft.ORIGINAL.keys())
        with patch.object(Path, 'read_bytes', side_effect=AssertionError('unexpected read')):
            for name in [*soft.ORIGINAL, '../model.py', 'resident.py']:
                with self.assertRaisesRegex(ValueError, 'original E428'):
                    soft.overlay(name, b'unpinned')
        self.sources('learning.py', 'old = 1\n', 'soft = 1\n', 'soft = 1\n')
        with patch.object(Path, 'read_bytes', return_value=b'soft = 0\n'), self.assertRaisesRegex(ValueError, 'donor'):
            soft.overlay('learning.py', b'old = 1\n')
        with patch.dict(soft.SCRIPTS, {'learning.py': '0'*64}), self.assertRaisesRegex(ValueError, 'output'):
            soft.overlay('learning.py', b'old = 1\n')


if __name__ == '__main__':
    unittest.main()
