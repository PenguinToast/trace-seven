"""E484 package builder. Add only the opt-in critic loss to E428's ordered PPO.

Both arms use these same three scripts. Only the treatment passes
--critic-loss soft. The worker does not import this build-time adapter.
"""
from hashlib import sha256
from pathlib import Path


ORIGINAL = {
    'native.py': '353d235ebb84dfbb2eb60420378fa0efd2afa9142c9831e505bbee2bd3c760b2',
    'model.py': '60f628a2c4d560bf8e889cc70c0f9ad451c465c2034b1394d9418f2f002457fb',
    'learning.py': '59d051d132b32e4b7ab4e4f98623aa9a080b1cb3487d23be28a9f06d92aa962c',
}
SCRIPTS = {
    'native.py': '744f6e2e563e56780b53e020286d3b7199a5535d735f4b38cfc2ffe42076f1ca',
    'model.py': '6b4a118780d1be6f12d6a04c1be40ed983dd6122f361c54c46f0aedfab308f96',
    'learning.py': 'c3f836eeb5a505b395eabca21d9c0af3deb399f0d25a9f2fd2abfa74df3eff5e',
}
_DONOR = {
    'native.py': 'c5f938bb23bc8a60f7ce19bd90c2bc986c320f14df3470c5a7075e6a29eae3b6',
    'model.py': '0246b3ec29a2769cf834a4f8ad05b81b7b7fcf4f585906c2ceee6e7400951caa',
    'learning.py': SCRIPTS['learning.py'],
}


def _between(text, first, last):
    if text.count(first) != 1 or text.count(last) != 1 or text.index(first) >= text.index(last):
        raise ValueError('Missing, repeated or reversed soft loss anchors')
    return text[text.index(first):text.index(last)]


def overlay(name: str, raw: bytes) -> bytes:
    """Return pinned LF source bytes, rejecting a different or already patched base."""
    if name not in ORIGINAL or not isinstance(raw, bytes) or sha256(raw).hexdigest() != ORIGINAL[name]:
        raise ValueError('Expected original E428 script')
    source = Path(__file__).with_name(name).read_bytes().replace(b'\r\n', b'\n')
    if sha256(source).hexdigest() != _DONOR[name]:
        raise ValueError('Changed soft loss donor ' + name)
    text, donor = raw.decode('utf8'), source.decode('utf8')

    def replace(old, new):
        nonlocal text
        if text.count(old) != 1:
            raise ValueError('Expected a unique E428 anchor in ' + name)
        text = text.replace(old, new)

    def insert(first, before):
        replace(before, _between(donor, first, before) + before)

    if name == 'native.py':
        insert('def _check_critic_loss(args):', 'def _check_runner_critic(args):')
        insert('    _check_critic_loss(args)\n', '    _check_runner_critic(args)\n')
        insert('        _check_critic_loss(opt)\n', '        _check_runner_critic(opt)\n')
        replace("'block_sample', 'runner_critic'):", "'block_sample', 'critic_loss', 'runner_critic'):")
        insert("    if hasattr(args, 'critic_loss'):\n", "    runner_critic = getattr(args, 'runner_critic', None)")
        insert("    p.add_argument('--critic-loss'", "    p.add_argument('--runner-critic'")
    elif name == 'model.py':
        replace('link_bounds=None, memory_credit=None):',
                'link_bounds=None, memory_credit=None, return_value_logit=False):')
        insert('        if return_value_logit and not training:', '        if memory_credit is not None and (')
        end = '\n\ndef _check_relation('
        replace(_between(text, '        value = self.value(critic_input).gather', end),
                _between(donor, '        if return_value_logit:\n', end))
    else:
        # The pre-change learner was byte-identical to E428.
        text = donor
    result = text.encode()
    if sha256(result).hexdigest() != SCRIPTS[name]:
        raise ValueError('Unexpected soft loss output ' + name)
    compile(result, name, 'exec')
    return result
