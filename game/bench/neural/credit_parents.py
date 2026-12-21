"""E991. Preserve four independent E900 streams for the credit timing trial.

Forecast is an independent pilot from two of these same starts. Do not
introduce its head, moments or evaluation results into this comparison.
"""
from relay_parents import BASE, LANES, PROFILE, ROUNDS, canonical, digest, require
from sustained_fork import Continuation

PLAN = '00daeb954c92140b34bf20cb6fef91ee44d359155cd06dab1b9c70034f6bf79f'
LAUNCH = '97c4fba113d5d1f2233b1f1d485dec53829c234925c626e9509e49863671eeca'
INPUTS = '4ca68bbbe1bb5be56591afa01c7e0652ad8e2aeccaa50ba8d3f60fdad9604d95'
MANIFEST = '20557346ece1634c5f412553167a36f1dec61dfb7d771e3124e3373badaf633b'
WORKER = 'e310e30ed00312bedadc3110fd779c4e5bbda9e8c0e7660d8bf1d418267c1b67'
REPORT = 'e4462260266a833117b116baf5d502e365edbdbc63c012a12b7076524539eafd'
ORIGINS = {
    'credit-a': ('af25ebf109d535a0b2b1d02066758339359ce711234bf72376658a60cfe69c74',
                 'c7267bd4f42e3205c673e15ec1be7768601b8b82b3ea1f957941afc9a9ca5f43'),
    'credit-b': ('b4e45c27b987c64e36136b9cb0dc5ec8ca9cbf888a7bb8411c57b8ff4074c0db',
                 'c02e010b78b33e83e0152c60f32cb8c7347f6881c13560da4e02fd44afa7df8e'),
}

source = Continuation(plan=PLAN, launch=LAUNCH, inputs=INPUTS, manifest=MANIFEST,
                      worker=WORKER, report=REPORT, origins=ORIGINS)
decode, admit = source.decode, source.admit


def restore(model, opt, state, args, record):
    from credit_live_registration import SEEDS
    source.restore(model, opt, state, args, record, SEEDS)


def lineage(course, job, lane):
    import stride_rule
    return source.lineage(course, stride_rule, job, lane)


def seal(attempt):
    import stride_results
    import stride_rule
    return source.seal(attempt, stride_results, stride_rule, 'stride.verified.json')
