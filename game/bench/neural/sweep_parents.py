"""E1100. Resume each of the four E1027 endpoints without crossing lanes."""
from relay_parents import BASE, LANES, PROFILE, ROUNDS, canonical, digest, require
from sustained_fork import Continuation

PLAN = '7b0422c4fa7272275998d0625c196882c7ddea070ceb3cf8f914c5bcf0e4ded7'
LAUNCH = 'c2aa8ac1686813d482cfb0471ff572e9a5776afc8d898769f5b5eac568843bf4'
INPUTS = '55e47265be2d5354a4bd04939e3b50f6c98df53fb6a953c30eea7bea81538487'
MANIFEST = 'd86019964cd87a81f47f83046a488519ae6395cca6be0d85100fa29c7746049f'
WORKER = 'e310e30ed00312bedadc3110fd779c4e5bbda9e8c0e7660d8bf1d418267c1b67'
REPORT = '144c3f735f5cbdf1fa975965cdfe4086cf173e25e7b677698e9bcc8d9567f01f'
ORIGINS = {
    'sweep-a': ('e6046f6b98d219a44d4f688dd122b55669181b181c2658bfa543fc02171adcca',
                '63a58885b7fd565bdfbb8dca1ad82a95c47fbddf10a35f37f8a7a737afdb0a22'),
    'sweep-b': ('401cb88b51da04d6717ef6bc50ead2f8b1b3b9dcb732fa0314ac0ac2e962a792',
                'b4a338fd55a8595d1bdcbe4f15ea6f8d6c6f95f2d43a03cc6c467a473bdf1c8e'),
}

source = Continuation(plan=PLAN, launch=LAUNCH, inputs=INPUTS, manifest=MANIFEST, worker=WORKER,
                      report=REPORT, origins=ORIGINS)
decode, admit = source.decode, source.admit


def restore(model, opt, state, args, record):
    from sweep_registration import SEEDS
    source.restore(model, opt, state, args, record, SEEDS)


def lineage(course, job, lane):
    import cache_rule
    return source.lineage(course, cache_rule, job, lane)


def seal(attempt):
    require(source.report == REPORT, 'Expected the verified E1027 terminal report')
    import cache_results
    import cache_rule
    return source.seal(attempt, cache_results, cache_rule, 'cache.verified.json')
