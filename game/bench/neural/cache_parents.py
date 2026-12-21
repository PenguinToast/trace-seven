"""E1027. Continue each E991 lane from its own verified 240th update."""
from relay_parents import BASE, LANES, PROFILE, ROUNDS, canonical, digest, require
from sustained_fork import Continuation

PLAN = 'e79d3b094b958846a373a42d57622dbc88317f4241f516870df8406ffbdb5c46'
LAUNCH = 'c084e494cc3b5da4565a67b08cdc9833cee6298fb9279d6509a48248dd460e7e'
INPUTS = '90698ce8c4f6bdf80683e4b3f3e27170d05a996d4f20c58b1aa310348e044f70'
MANIFEST = '3348aba074e022e05ea20a34791387bd8325bf5fb8ae45c3a1a5e777fc168f77'
WORKER = 'e310e30ed00312bedadc3110fd779c4e5bbda9e8c0e7660d8bf1d418267c1b67'
REPORT = None
ORIGINS = {
    'cache-a': ('1ece005dbb453c1936ad5b062de033a863bd5db574c297c23fdd85abc3ac2a13',
                '351c5590e6b29753c71f52f221652d01e83de54c92479ddb08483a7d790f44b8'),
    'cache-b': ('2053cd94e084cb00369a0015f3f3825b0222887521e9ed47f7ec605928d75734',
                'f02d7dc33fb77990e7ac08e392a80567e1ebf3a4ffc90939b101bcc483158545'),
}

# The CPU fixture can test all four assignments before a terminal report
# exists. Only seal() may extract parents from the real signed archives.
source = Continuation(plan=PLAN, launch=LAUNCH, inputs=INPUTS, manifest=MANIFEST, worker=WORKER,
                      report=REPORT or digest(b'E1027 CPU fixtures only'), origins=ORIGINS)
decode, admit = source.decode, source.admit


def restore(model, opt, state, args, record):
    from cache_registration import SEEDS
    source.restore(model, opt, state, args, record, SEEDS)


def lineage(course, job, lane):
    import credit_rule
    return source.lineage(course, credit_rule, job, lane)


def seal(attempt):
    require(REPORT is not None and source.report == REPORT, 'Expected the verified E991 terminal report')
    import credit_results
    import credit_rule
    return source.seal(attempt, credit_results, credit_rule, 'credit.verified.json')
