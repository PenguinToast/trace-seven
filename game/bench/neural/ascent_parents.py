"""E1268. Continue all four terminal Reach checkpoints at their original rates."""
from relay_parents import BASE, LANES, PROFILE, ROUNDS, canonical, digest, require
from sustained_fork import Continuation

PLAN = '874eace4639d961ceb90839e268da66b43687a014964fdf9a04fe40425609ee7'
LAUNCH = '6a86e15e392992eb885d3e5f7884732215f48b19ceb1b5a5b8f5c9dd1d0480c8'
INPUTS = 'a9d1803dcfb51ea32ef364c0e38da363a2cb16ab633a977d904b8b79436c6389'
MANIFEST = '538ebdb37f64fffdcd36d055d7ae286a4897ca35626923cce6170986c85b2271'
WORKER = 'e310e30ed00312bedadc3110fd779c4e5bbda9e8c0e7660d8bf1d418267c1b67'
REPORT = 'eef5d2e957a5ed86527f64995515da9047e68abf401bafe8f828abac15874808'
PARENTS = 'a59dc03ca211f1f9cc55009693f67d91a58ba85a52b784296458a5cd644664e9'
ORIGINS = {
    'ascent-a': ('1b63cb6ea0129037fbe818814e5f0653e543b799b198c21402572d6f98a440e7',
                 '3c7f4c1bfee8bf9a62160beb6ae0cc31c6b61b5124476f706f14d571305be8c5'),
    'ascent-b': ('5c2aa0dd83dc217449b926cb107e18b752ca6681de1e337895e9ab2ae9b595dc',
                 'fcc72e499f7b4c1fdabbba994bb8a0f54019149924f998383247cdeab1843d7c'),
}

source = Continuation(plan=PLAN, launch=LAUNCH, inputs=INPUTS, manifest=MANIFEST, worker=WORKER,
                      report=REPORT, origins=ORIGINS)
decode, admit = source.decode, source.admit


def restore(model, opt, state, args, record):
    from ascent_registration import SEEDS
    source.restore(model, opt, state, args, record, SEEDS)


def lineage(course, job, lane):
    import reach_rule
    return source.lineage(course, reach_rule, job, lane)


def seal(attempt):
    import reach_results
    import reach_rule
    require(REPORT and source.report == REPORT, 'Expected the verified E1239 terminal report')
    raw, blobs = source.seal(attempt, reach_results, reach_rule, 'reach.verified.json')
    require(PARENTS and digest(raw) == PARENTS, 'Unexpected Ascent optimizer manifest')
    return raw, blobs
