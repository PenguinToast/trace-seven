"""Opt-in E471 board cast for a private copy of the E428 two-pass learner.

Only the ordinary ordered, dense, three-block PPO path is eligible. Call
inject on the original model bytes before constructing the learner. The
result still runs the stock graph unless the context below is active.
"""
from contextlib import contextmanager
from hashlib import sha256
from unittest.mock import patch


# The package builder runs on the operator without Torch.
MODEL = '60f628a2c4d560bf8e889cc70c0f9ad451c465c2034b1394d9418f2f002457fb'


def inject(data):
    if sha256(data).hexdigest() != MODEL:
        raise ValueError('Expected the original E428 policy')
    source = data.decode()
    for old, new in (
        ('            last = previous(pieces, prior) if previous else prior[:, None].float() @ pieces',
         """            read = getattr(self, '_join_cast', None) if menu else None
            if read:
                normalized_moves = self.input_norm(moves)
                last, left, right = read(pieces, normalized_moves, prior)
            else:
                last = previous(pieces, prior) if previous else prior[:, None].float() @ pieces"""),
        ("""        normalized_moves = self.input_norm(moves)
        options = normalized_moves if board_kv is not None else torch.cat([live_pieces, normalized_moves], 1)""",
         """        if not (self.linked and read):
            normalized_moves = self.input_norm(moves)
            options = normalized_moves if board_kv is not None else torch.cat([live_pieces, normalized_moves], 1)"""),
        ('        for i, block in enumerate(self.blocks):\n            z = block(z, options, valid,',
         """        for i, block in enumerate(self.blocks):
            if self.linked and read:
                options = left if i == 0 else right
            z = block(z, options, valid,"""),
    ):
        if source.count(old) != 1:
            raise ValueError('Missing E428 model hook')
        source = source.replace(old, new)
    compile(source, 'model.py', 'exec')
    return source.encode()


@contextmanager
def use(net):
    import torch
    import join_cast

    if (not net.linked or net.width != 192 or len(net.blocks) != 3 or tuple(net._board_reads) != (0, 2)
            or net._index_mode != 'padding' or getattr(net, '_pointer_read', None)
            or hasattr(net, '_join_cast')):
        raise ValueError('Expected three-block dense E428 policy')
    counts = dict(shared=0, dense=0, board=0, actions=0)

    def read(pieces, moves, prior):
        previous, left, right = join_cast.joined(pieces, moves, prior)
        if left.dtype == torch.bfloat16:
            if left is right or left.data_ptr() != right.data_ptr():
                raise ValueError('Missing separate gradient edges on shared storage')
            counts['shared'] += 1
        else:
            counts['dense'] += 1
        counts['board'] += len(pieces)*pieces.size(1)
        counts['actions'] += len(moves)*moves.size(1)
        return previous, left, right

    with patch.object(net, '_join_cast', read, create=True):
        yield counts
