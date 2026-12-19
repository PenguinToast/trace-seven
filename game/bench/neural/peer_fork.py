"""Build the isolated E538 learner from the authenticated E475 source.

Both arms carry E428 A0's AdamW moments at the original learning rate.
The optimizer, actor and critic always belong to the learner. Each peer
has a dedicated inference copy and no stored optimizer on device.
"""
from hashlib import sha256


PINS = {
    'native.py': '1ea4832c7ca2a1de740f90a2f4eff5f473b72ed61eb7be7b5ef28325e3f34015',
    'warm_rate.py': '660b8259c7091cfa923591a446a5e6171a9e9207eca1fe60054bdaf9fc34ce58',
}
MODULES = ('peer_sources.py', 'peer_league.py', 'lagged_credit.py', 'lagged_actors.py')


def inject(name, data):
    if name not in PINS or sha256(data).hexdigest() != PINS[name]:
        raise ValueError('Wrong E475 peer base')
    # A new isolated interpreter uses only these four fixed seed assignments.
    changes = {
        'warm_rate.py': (
            ('def assignment(seed, lane, workload):',
             'from peer_league import SEEDS, assignment as peer_assignment\n'
             'PARENTS = {seed: PARENTS[673] for seed in SEEDS}\n\n\n'
             'def assignment(seed, lane, workload):'),
            ("    lower = lane == ('lane1' if seed == 673 else 'lane0')",
             "    opening = peer_assignment(seed, lane, 0)"),
            ('rate=LOWER if lower else BASE)', 'rate=BASE, opening=opening)'),
            ('(4, 2, 2)', '(4, 8, 2)'),
            ("require(metadata['warm_rate'] == record and metadata['source'] == str(args.checkpoint)",
             "require(metadata['league'] == peer_assignment(args.seed, args.output.name, state['step']//2 - 1)\n"
             "                and metadata['warm_rate'] == record and metadata['source'] == str(args.checkpoint)"),
            ("(2 if args.device == 'cpu' else 432)", "(8 if args.device == 'cpu' else 432)", 2),
        ),
        'native.py': (
            ('    for i, source in enumerate(rounds):',
             '    from peer_league import League\n'
             '    league = League(args, model, graphs, teacher_free, source_hash)\n'
             '    for i, source in enumerate(rounds):'),
            ('        if args.stream_audit:\n            from native_audit import ChunkAudit, StreamAudit',
             "        treatment['league'] = league.begin(i, info['games'])\n"
             '        if args.stream_audit:\n            from native_audit import ChunkAudit, StreamAudit'),
            (' = play(primary, jobs,', ' = league.play(primary, jobs,'),
            (' = play(dict(settings, parallel=width),', ' = league.play(dict(settings, parallel=width),'),
            ('        sequences, masks, digest, behavior, decisions, clock_info = prepared',
             '        prepared = league.credit(prepared, results, trajectories, sim)\n'
             '        sequences, masks, digest, behavior, decisions, clock_info = prepared'),
        ),
    }
    code = data.decode()
    for original, new, *counts in changes[name]:
        if code.count(original) != (counts or [1])[0]:
            raise ValueError('Unexpected peer hook '+original)
        code = code.replace(original, new)
    compile(code, name, 'exec')
    return code.encode()
