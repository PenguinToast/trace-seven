"""Reclaim closed Scratch workspaces under the next exclusive dual claim.

Retain the originals, every remote staging base, every measured checkpoint
and both terminal archives. No directory scans or partial deletion retries.
"""
from functools import partial
import os
from pathlib import Path
import re

import expired_inputs as owner
import late_plan
import retire_rounds
import retire_sequence
import retire_tapes
import shared_failed
from shared_space import _save
import stream_follow as follow
from stream_follow import check, d
import stream_plan


REPORT = 'late.verified.json'
PRIOR = late_plan.TARGET/'attempt-c8edbc2eead0418aab2356716eae3b26'
SELECTION = '9dfaa3d0e274226cc59b3f6afb90aca65fa42b7e9bdf8586c4fb7d89e5a38a93'
SIGNED = '81482a6ff87218f8048ddadaef415416c17fcad26b8879fb795ce7de73676cb5'
# E844 has 160 new 31.3 MB optimizer states and under 1 GB of staged
# inputs. Reserve more space for training than the original 6 GB, and
# bound the concurrent snapshot backlog separately on this same plan.
LIVE_BYTES = 7_000_000_000
UPLOAD_BYTES = 4_000_000_000
MINIMUM = LIVE_BYTES + UPLOAD_BYTES
MIXED = 'cloud-mixed-e1205'
GROW = 'cloud-grow-e1201'
REACH = 'cloud-reach-e1239'
ASCENT = 'cloud-ascent-e1268'
TRAVERSE = 'cloud-traverse-e1343'
ADVANCE = 'cloud-advance-e1442'
VOYAGE = 'cloud-voyage-e1505'
LINE = 'cloud-line-e1534'
PLANNING = ('cloud-forkfirst-e1367', 'cloud-forksecond-e1367')
SUMMIT = 'cloud-summit-e1293'
SEQUENCE = 'cloud-sequence-e1276'
CADENCE = 'cloud-cadence-e1304'
OUTLOOK = 'cloud-outlook-e1351'
UNROLL = 'cloud-unroll-e1278'
STITCH = 'cloud-stitch-e1259'
MIXED_SELECTION = '9fa025dd3a8d78e0a04fc997bbdfa495946ec872cb33a42c3e2bfce5e532a8ad'
GROW_REPORT = 'ed47764421341a82d6ce62c813fd3278e38e634f1b12c802ca194d87b55f835c'
RESPONSE = 'cloud-response-e1189'
ROUTE = 'cloud-route-e1174'
ROUTE_ATTEMPT = 'attempt-f7a6d66e932b40a9942500422782542e'
ROUTE_SELECTION = 'e008bbaae08d0384d5be102b5265003ce4b72484f6fa8598ab077fbd8d0c6d9c'
LAG = 'cloud-lag-e1165'
LAG_ATTEMPT = 'attempt-43c7cc3ab2654bb49ad6851670c66c44'
LAG_SELECTION = '7dad0fc73539a05bb9509213a17836abf61f725cf427bf713d2f89a1c638f9ad'
SUSTAIN = 'cloud-sustain-e1148'
SUSTAIN_ATTEMPT = 'attempt-09035fdda6d7497986ba8fd92eb33604'
SUSTAIN_SELECTION = '01c037295359be17a669f581b108523c6a646b8659490bad277cabbfc5330369'
AGE = 'cloud-age-e1115'
AGE_ATTEMPT = 'attempt-285881b847ed40ecae8390f650c23caa'
AGE_SELECTION = 'd83f0aa443c79cfe66eec6323f5c56a8da32cc16cb55e98a8b1c9ef597e50932'
SWEEP = 'cloud-sweep-e1100'
SWEEP_ATTEMPT = 'attempt-c804e8dbce1f407291d42e6d15e97081'
SWEEP_SELECTION = '658167b2fcfa66699bfb86118e98a59803008a98cbf462a4c78e6f62e7f50bf3'
PLACEMENT = 'cloud-placement-e1056'
PLACEMENT_ATTEMPT = 'attempt-63734758843440e6923ae805e6b6ee5e'
PLACEMENT_SELECTION = '00d9044d3f512414da23f6b7c6d2e347e27edb3825f9557dae58eacbabc577f7'
CONTEXT = 'cloud-context-e1047'
CONTEXT_ATTEMPT = 'attempt-acec59604bd64cd89d10680808c3b4f9'
CONTEXT_SELECTION = 'de6fc266c587f2f12d8344da6ce4ca742e036617dcfd2b350128c014221528f8'
CACHE = 'cloud-cache-e1027'
CACHE_ATTEMPT = 'attempt-fa68ec0aeee54ab2837aef97c11e2dd2'
CACHE_SELECTION = 'c0644a44cdc27a4fa154df33c475fd5e2af8cc15fe04f630e4015681b85ccef0'
ANCHOR = 'cloud-anchor-e1010'
ANCHOR_ATTEMPT = 'attempt-afd906aaf881466e83f00237e554fdd0'
ANCHOR_SELECTION = '78f203b771a2b56612f002c4a8b78848dba115db34250c32b1fc3055ef3a695b'
CREDIT = 'cloud-credit-e991'
CREDIT_ATTEMPT = 'attempt-959e0d37d25b49c6b0a8efaa39d04e4d'
CREDIT_SELECTION = '8c2ab602fe9d2aec6dca39fbb1bd23f1bfec1a5501259e4c73810acc51e7489c'
TEMPO = 'cloud-tempo-e983'
TEMPO_ATTEMPT = 'attempt-81b430386e4749cf848e4fbfa2be9af1'
TEMPO_SELECTION = 'db62f20cbf881eb1c7b250765a451c51ffd432b051fbb830f2210f1039210a32'
FORECAST = 'cloud-forecast-e907'
FORECAST_ATTEMPT = 'attempt-d8cfc29e64724b1fb3f62eccfb8b7815'
FORECAST_SELECTION = '8ae31be6dcc60eba9cd6ffefe08b37a170ea801a6d3144b425b128959e44b4b7'
STRIDE = 'cloud-stride-e900'
# Locked only after staging Stride and measuring its authenticated package.
# A successor preview or an operator-supplied count cannot open this gate.
STRIDE_ATTEMPT = 'attempt-7f243bde3ab3411fa2802d47d4d18a1a'
STRIDE_SELECTION = 'a183ff4d1c925dc98a25ec0dfcb2b85dfa3bb483bfe95ba5629293b458d56a49'
STRIDE_INPUT_BYTES = 518_174_457  # 1,173 private files plus one private archive
RELAY = 'cloud-relay-e859'
RELAY_ATTEMPT = 'attempt-e9aff00db0bd4ba1bd1aa98cc5b76553'
RELAY_SELECTION = '65bde2d44717b0cb10d749c1bffc0081399ff769f85343ccb4f650bc3d5630e8'
CIRCUIT_ATTEMPT = 'attempt-af35537aee004c1ba46511940f59648e'
CIRCUIT_SELECTION = '924eb00366a6e4a70816346f367d3372c31f8f38ac2a95578b818f5de41c0636'


def upload_limit(root):
    if root in (RESPONSE, MIXED):
        # Eight outstanding snapshots, each capped by async_cloud.freeze.
        return 8 * (256 << 20)
    # Keep the full 7 GB training reserve. E849 backpressures the uploader
    # sooner while old terminal backups and their delta bases stay intact.
    # E851 publishes and retires during training. Preserve the same space
    # for both trainers and bound concurrent frozen copies separately.
    if root in (GROW, REACH, ASCENT, SUMMIT, TRAVERSE, ADVANCE, VOYAGE, LINE, *PLANNING, STITCH, SEQUENCE, UNROLL, OUTLOOK, CADENCE, 'cloud-circuit-e851', RELAY, STRIDE, LAG, ROUTE, FORECAST, TEMPO, CREDIT, ANCHOR, CACHE, CONTEXT, PLACEMENT, SWEEP, AGE, SUSTAIN):
        return 2_000_000_000
    check(root in ('cloud-stream-e844', 'cloud-frontier-e849'), 'Unknown streamed workspace')
    return UPLOAD_BYTES if root == 'cloud-stream-e844' else 3_000_000_000


def _cache_origins(root, target, handoff):
    """E1010 supplies the lease. E991 alone supplies all four optimizers."""
    import json
    import credit_live_plan as credit
    sealed, course, _ = target._sealed(root)
    previous = credit.TARGET.absolute()/CREDIT_ATTEMPT
    report = previous/'credit.verified.json'
    check(shared_failed.regular(report) and shared_failed.regular(previous/'selection.json')
          and d.digest(previous/'selection.json') == CREDIT_SELECTION,
          'Wrong E991 training attempt')
    raw = report.read_bytes()
    parents = target.parents
    check(parents.digest(raw) == parents.REPORT, 'Changed E991 terminal report')
    result = json.loads(raw)
    manifest = (root/'origins.json').read_bytes()
    check(parents.digest(manifest) == sealed['origins']
          and json.loads(manifest)['report'] == parents.digest(parents.canonical(result))
          and result['games'] == 4*240*432, 'Changed E991 training proof')
    devices = zip(target.SEEDS, handoff['devices'], result['devices'], strict=True)
    for slot, (name, trial, device) in enumerate(devices):
        pair = course.parents[name]
        start = trial['detail']['parent']
        original = pair[f'lane{slot}']
        check(trial['job'] == 'anchor-'+name[-1] and device['job'] == 'credit-'+name[-1]
              and original['initial'] == start['checkpoint'] and original['initial_steps'] == start['adam_steps'],
              'Changed E900 baseline across E991 and E1010')
        for lane in ('lane0', 'lane1'):
            endpoint = pair[lane]
            check(endpoint['job'] == device['job'] and endpoint['archive'] == device['archive']
                  and endpoint['checkpoint'] == device['endpoints'][lane]
                  and endpoint['adam_steps'] == device['training'][lane]['steps'],
                  'Changed E991 optimizer endpoint')


def _sweep_origins(root, target):
    """The preceding job supplies the lease. Training resumes from Cache."""
    import json
    import cache_plan
    import sweep_parents as parents
    pilot = root.name == AGE
    sealed, course, _ = target._sealed(root)
    prior = cache_plan.TARGET.absolute()/CACHE_ATTEMPT
    report = prior/'cache.verified.json'
    check(shared_failed.regular(report) and shared_failed.regular(prior/'selection.json')
          and d.digest(prior/'selection.json') == CACHE_SELECTION
          and (parents.PLAN, parents.LAUNCH) == (cache_plan.PLAN, cache_plan.LAUNCH),
          'Wrong E1027 training attempt')
    raw = report.read_bytes()
    check(parents.digest(raw) == parents.REPORT, 'Changed E1027 terminal report')
    result = json.loads(raw)
    manifest = (root/'origins.json').read_bytes()
    check(parents.digest(manifest) == sealed['origins']
          and json.loads(manifest)['report'] == parents.digest(parents.canonical(result))
          and result['games'] == 4*240*432
          and tuple(target.SEEDS) == (('age-a', 'age-b') if pilot else ('sweep-a', 'sweep-b')), 'Changed E1027 training proof')
    for slot, (name, device) in enumerate(zip(target.SEEDS, result['devices'], strict=True)):
        check((device['slot'], device['job']) == (slot, 'cache-'+name[-1]), 'Changed E1027 device')
        for lane in ((slot,) if pilot else (0, 1)):
            key = f'lane{lane}'
            endpoint = course.parents[name] if pilot else course.parents[name][key]
            if pilot:
                check(endpoint['rate'] == target.parents.BASE, 'Expected lower-rate E1027 parent')
            stats = device['training'][key]
            check((endpoint['job'], endpoint['lane'], endpoint['update']) == (device['job'], lane, 240)
                  and endpoint['archive'] == device['archive']
                  and endpoint['checkpoint'] == device['endpoints'][key]
                  and endpoint['initial'] == stats['parent'] and endpoint['seed'] == stats['seed']
                  and endpoint['rate'] == stats['rate'] and endpoint['adam_steps'] == stats['steps'],
                  'Changed E1027 optimizer endpoint')


def _sustain_origins(root, target):
    """Age releases the lease. Reproduce the four original Sweep endpoints."""
    import sweep_plan
    prior = sweep_plan.TARGET.absolute()/SWEEP_ATTEMPT
    check(shared_failed.regular(prior/'selection.json') and d.digest(prior/'selection.json') == SWEEP_SELECTION
          and (target.parents.PLAN, target.parents.LAUNCH) == (sweep_plan.PLAN, sweep_plan.LAUNCH)
          and tuple(target.SEEDS) == ('sustain-a', 'sustain-b'), 'Wrong E1100 training attempt')
    # Reuse the operator's full report, lane, age, terminal archive and weight
    # checks. A partial publication or a report from another attempt cannot pass.
    manifest = target.parents.seal(prior)[0]
    sealed, course, _ = target._sealed(root)
    check(shared_failed.regular(root/'origins.json') and (root/'origins.json').read_bytes() == manifest
          and target.parents.digest(manifest) == sealed['origins']
          and target.parents.decode(manifest, sealed['origins']) == course.parents,
          'Changed E1100 optimizer endpoints')


def scope(folder, key, after, receipt, instance, *, verify_archive=True):
    if folder.parent.name == MIXED:
        # This control inherits a lease, never Grow's trained weights.
        import mixed_follow as mixed
        check(key == mixed.plan.LAUNCH and d.digest(folder/'selection.json') == MIXED_SELECTION,
              'Changed mixed selection')
        proof, reader = mixed.contract(folder, receipt, instance, after)
        check(d.digest(proof) == GROW_REPORT, 'Changed Grow terminal report')
        if verify_archive:
            mixed.prior.verify_prior(proof, reader)
        return mixed.previous.plan, proof.name
    if folder.parent.name in (RELAY, STRIDE, FORECAST, TEMPO, CREDIT, ANCHOR, CACHE, CONTEXT, PLACEMENT, SWEEP, AGE, SUSTAIN, LAG, ROUTE):
        if folder.parent.name == ROUTE:
            import lag_plan as source
            import lag_results as reader
            import route_plan as target
            import route_admission
            route_admission.admission()
            prior, selection = source.TARGET/LAG_ATTEMPT, LAG_SELECTION
            report, reason = 'lag.verified.json', 'Expected sealed E1174 after E1165'
        elif folder.parent.name == LAG:
            import sustain_plan as source
            import sustain_results as reader
            import lag_plan as target
            prior, selection = source.TARGET/SUSTAIN_ATTEMPT, SUSTAIN_SELECTION
            report, reason = 'sustain.verified.json', 'Expected sealed E1165 after E1148'
        elif folder.parent.name == SUSTAIN:
            import age_plan as source
            import age_results as reader
            import sustain_plan as target
            prior, selection = source.TARGET/AGE_ATTEMPT, AGE_SELECTION
            report, reason = 'age.verified.json', 'Expected sealed E1148 after E1115'
        elif folder.parent.name == AGE:
            import sweep_plan as source
            import sweep_results as reader
            import age_plan as target
            prior, selection = source.TARGET/SWEEP_ATTEMPT, SWEEP_SELECTION
            report, reason = 'sweep.verified.json', 'Expected sealed E1115 after E1100'
        elif folder.parent.name == SWEEP:
            import placement_plan as source
            import placement_results as reader
            import sweep_plan as target
            prior, selection = source.TARGET/PLACEMENT_ATTEMPT, PLACEMENT_SELECTION
            report, reason = 'placement.verified.json', 'Expected sealed E1100 after E1056'
        elif folder.parent.name == PLACEMENT:
            import context_plan as source
            import context_results as reader
            import placement_plan as target
            prior, selection = source.TARGET/CONTEXT_ATTEMPT, CONTEXT_SELECTION
            report, reason = 'context.verified.json', 'Expected sealed E1056 after E1047'
        elif folder.parent.name == CONTEXT:
            import cache_plan as source
            import cache_results as reader
            import context_plan as target
            prior, selection = source.TARGET/CACHE_ATTEMPT, CACHE_SELECTION
            report, reason = 'cache.verified.json', 'Expected sealed E1047 after E1027'
        elif folder.parent.name == CACHE:
            import anchor_plan as source
            import anchor_results as reader
            import cache_plan as target
            prior, selection = source.TARGET/ANCHOR_ATTEMPT, ANCHOR_SELECTION
            report, reason = 'anchor.verified.json', 'Expected sealed E1027 after E1010'
        elif folder.parent.name == ANCHOR:
            import credit_live_plan as source
            import credit_results as reader
            import anchor_plan as target
            prior, selection = source.TARGET/CREDIT_ATTEMPT, CREDIT_SELECTION
            report, reason = 'credit.verified.json', 'Expected sealed historical trial after E991'
        elif folder.parent.name == CREDIT:
            import tempo_plan as source
            import tempo_results as reader
            import credit_live_plan as target
            prior, selection = source.TARGET/TEMPO_ATTEMPT, TEMPO_SELECTION
            report, reason = 'tempo.verified.json', 'Expected sealed E991 timing trial after E983'
        elif folder.parent.name == TEMPO:
            import forecast_plan as source
            import forecast_results as reader
            import tempo_plan as target
            prior, selection = source.TARGET/FORECAST_ATTEMPT, FORECAST_SELECTION
            report, reason = 'forecast.verified.json', 'Expected a sealed learning-rate fork after E907'
        elif folder.parent.name == FORECAST:
            import stride_plan as source
            import stride_results as reader
            import forecast_plan as target
            check(re.fullmatch('attempt-[0-9a-f]{32}', STRIDE_ATTEMPT or '')
                  and re.fullmatch('[0-9a-f]{64}', STRIDE_SELECTION or '')
                  and type(STRIDE_INPUT_BYTES) is int and STRIDE_INPUT_BYTES > 0,
                  'Missing checked E900 inventory')
            prior, selection = source.TARGET/STRIDE_ATTEMPT, STRIDE_SELECTION
            report, reason = 'stride.verified.json', 'Expected sealed forecast and online E900 retirement'
        elif folder.parent.name == STRIDE:
            import relay_plan as source
            import relay_results as reader
            import stride_plan as target
            prior, selection = source.TARGET/RELAY_ATTEMPT, RELAY_SELECTION
            report, reason = 'relay.verified.json', 'Expected sealed stride and online E859 retirement'
        else:
            import circuit_plan as source
            import circuit_results as reader
            import relay_plan as target
            prior, selection = source.TARGET/CIRCUIT_ATTEMPT, CIRCUIT_SELECTION
            report, reason = 'circuit.verified.json', 'Expected sealed relay and online E851 retirement'
        signed = None
        check(all(re.fullmatch('[0-9a-f]{64}', pin or '') for pin in (target.PLAN, target.LAUNCH))
              and target.TARGET.name == folder.parent.name
              and (folder.parent.name in (PLACEMENT, SWEEP, SUSTAIN, ROUTE) or not any(
                  os.path.lexists(after/f'retire-window.{stage}.json') for stage in ('intent', 'done'))),
              reason)
    elif folder.parent.name == 'cloud-circuit-e851':
        import circuit_plan
        import frontier_plan
        import frontier_results as reader
        source, target = frontier_plan, circuit_plan
        prior = source.TARGET/'attempt-4e970935c05f4b189088a62b0de74b54'
        selection = '0923107d5f73c413dac9143cc2d06d61309252a9e0fb2889163ad23adef490af'
        report = 'frontier.verified.json'
        signed = None
    elif folder.parent.name == 'cloud-frontier-e849':
        import frontier_plan
        import stream_curve_results as reader
        source, target = stream_plan, frontier_plan
        prior = source.TARGET/'attempt-47be3a12777a4488ad91421450c688a8'
        selection = 'fbb990cdb4d887353f41c75fd96d429d888347919010bc703c6a3de10bd47d84'
        report = 'stream.verified.json'
        signed = None
    else:
        source, target = late_plan, stream_plan
        prior, selection, report, signed = PRIOR, SELECTION, REPORT, SIGNED
    check(folder.parent == target.TARGET.resolve(strict=True) and key == target.LAUNCH
          and after == prior.absolute() == after.resolve(strict=True)
          and after.parent.parent == receipt.parent.parent.parent == Path('.neural').resolve()
          and instance == shared_failed.INSTANCE and d.digest(receipt) == shared_failed.LEASE
          and d.digest(after/'selection.json') == selection
          and (after/report).resolve(strict=True) == after/report
          and not any(os.path.lexists(p/'sequence.json') for p in (after, folder)),
          'Wrong stream handoff')
    if folder.parent.name in (PLACEMENT, SWEEP, SUSTAIN, ROUTE):
        _pilot_retired(folder, after)
    if signed is None and verify_archive:
        # Recompute the complete predecessor report from the two committed
        # archives. This also works for a successor staged before they close.
        import json
        result = reader.report(after)
        check(owner._read(after/report) == json.loads(json.dumps(result, allow_nan=False)),
              'Changed streaming predecessor result')
        if folder.parent.name == ROUTE:
            # The labels differ. Require the exact starting Sweep weights,
            # optimizer and history on both sides, irrespective of E1165 wins.
            _, course, _ = target._sealed(folder.parent)
            origins = source.parents.decode((after.parent/'origins.json').read_bytes(), source.adapter.PARENTS)
            for slot, (name, row) in enumerate(zip(target.SEEDS, result['devices'], strict=True)):
                job = 'lag-'+name[-1]
                check((row['slot'], row['job']) == (slot, job)
                      and row['detail']['parent'] == origins[job] == course.parents[name],
                      'Changed E1100 route starting state')
        elif folder.parent.name == SUSTAIN:
            _sustain_origins(folder.parent, target)
        elif folder.parent.name in (SWEEP, AGE):
            _sweep_origins(folder.parent, target)
        elif folder.parent.name == PLACEMENT:
            # The same optimizer must start both pilots. E1047's final policy
            # and the higher-rate E991 sibling are never staging parents.
            _, course, _ = target._sealed(folder.parent)
            origins = source.parents.decode((after.parent/'origins.json').read_bytes(), source.adapter.PARENTS)
            expected = {}
            for slot, (name, row) in enumerate(zip(target.SEEDS, result['devices'], strict=True)):
                job = 'context-'+name[-1]
                expected[name] = origins[job]
                check((row['slot'], row['job']) == (slot, job) and row['detail']['parent'] == expected[name],
                      'Changed E1047 starting optimizer')
            check(course.parents == expected, 'Changed E991 placement trial origins')
        elif folder.parent.name == CACHE:
            _cache_origins(folder.parent, target, result)
        elif folder.parent.name in (ANCHOR, CONTEXT, LAG):
            # These pilots restart the lower-rate optimizers at the start of
            # the prior course. Its terminal weights never enter the fork.
            prefix, label = {ANCHOR: ('credit-', 'E991'), CONTEXT: ('cache-', 'E1027'),
                             LAG: ('sustain-', 'E1148')}[folder.parent.name]
            _, course, _ = target._sealed(folder.parent)
            origins = source.parents.decode((after.parent/'origins.json').read_bytes(), source.adapter.PARENTS)
            expected = {}
            for name, row in zip(target.SEEDS, result['devices'], strict=True):
                job = prefix+name[-1]
                lane = 'lane'+str(target.parents.STREAMS[name][1])
                expected[name] = origins[job][lane]
                check(row['job'] == job and row['training'][lane]['parent'] == expected[name]['checkpoint'],
                      f'Changed {label} terminal parent')
            check(course.parents == expected,
                  'Changed E991 context trial origins' if folder.parent.name == CONTEXT else
                  'Changed E1100 Runner delay origins' if folder.parent.name == LAG else 'Changed E900 historical trial origins')
        elif folder.parent.name == CREDIT:
            # The sealed package binds all four E900 streams. E983 restarted
            # only the two slower-rate parents. Match their full provenance.
            _, course, _ = target._sealed(folder.parent)
            for slot, (arm, row) in enumerate(zip('ab', result['devices'], strict=True)):
                check(course.parents['credit-'+arm]['lane'+str(slot)] == row['detail']['parent'],
                      'Changed E900 staging trial origins')
        elif folder.parent.name == TEMPO:
            # The scheduler follows E907, but each pair restarts the original
            # E900 optimizer. Verify both sealed origins independently.
            _, course, _ = target._sealed(folder.parent)
            expected = {'tempo-'+arm: row['detail']['parent']
                        for arm, row in zip('ab', result['devices'], strict=True)}
            check(course.parents == expected, 'Changed E900 learning-rate fork origins')
        elif folder.parent.name in (STRIDE, FORECAST):
            # The new package must bind the very report authorizing this
            # retirement. Never derive future pins from a preview or a prefix.
            signed_plan, _, _ = target._sealed(folder.parent)
            raw = (folder.parent/'origins.json').read_bytes()
            check(target.parents.digest(raw) == signed_plan['origins']
                  and json.loads(raw)['report'] == target.parents.digest(target.parents.canonical(result)),
                  'Changed Stride predecessor proof' if folder.parent.name == STRIDE else 'Changed forecast predecessor proof')
    elif signed is not None:
        check(d.digest(after/report) == signed, 'Changed predecessor report')
    return source, report


def inventory(previews, source=late_plan):
    t, i = previews['tapes'], previews['inputs']
    if source.TARGET.name in ('cloud-circuit-e851', RELAY, STRIDE, SUSTAIN, GROW):
        # Each device has one private inputs.tar.gz in addition to the
        # authorized deployed files. The shared staging archive is excluded.
        if source.TARGET.name == GROW:
            import grow_plan as expected
            lane = dict(files=665, bytes=367_047_668, missing=0)
            check((t['files'], t['total_bytes']) == (2882, 1_094_817_431), 'Changed Grow tapes')
        elif source.TARGET.name == SUSTAIN:
            import sustain_plan as expected
            # Retain the shared package and all four staged parent weights.
            lane = dict(files=665, bytes=366_195_997, missing=0)
        elif source.TARGET.name == STRIDE:
            import stride_plan as expected
            check(type(STRIDE_INPUT_BYTES) is int and STRIDE_INPUT_BYTES > 0
                  and re.fullmatch('[0-9a-f]{64}', source.LAUNCH or ''), 'Unsealed E900 inventory')
            lane = dict(files=1174, bytes=STRIDE_INPUT_BYTES, missing=0)
        elif source.TARGET.name == RELAY:
            import relay_plan as expected
            lane = dict(files=664, bytes=480_070_098, missing=0)
        else:
            import circuit_plan as expected
            lane = dict(files=659, bytes=479_308_298, missing=0)
        check(source is expected and i['launch'] == source.LAUNCH and i['committed'] is False
              and i['seed'] is False and i['slots'] == {'0': lane, '1': lane}
              and i['total_bytes'] == 2*lane['bytes'], 'Unexpected training input copies')
        # Each round includes three tapes per lane and may have
        # additional repair evidence. retire_tapes authenticates their exact
        # paths, sizes and hashes against the verified terminal archives.
        check(t['launch'] == source.LAUNCH and t['committed'] is False
              and len(t['batches'])*retire_tapes.BATCH == source.ROUNDS, 'Incomplete training tapes')
        count = size = 0
        low = 2*retire_tapes.BATCH*len(retire_tapes.SUFFIXES)
        high = low + 2*retire_tapes.BATCH*len(retire_tapes.CIRCUIT_REPAIRS)
        for batch in t['batches']:
            check(batch['launch'] == source.LAUNCH and batch['seed'] is False and batch['committed'] is False
                  and set(batch['slots']) == {'0', '1'}, 'Wrong training tape batch')
            rows = batch['slots'].values()
            check(all(low <= row['files'] <= high and row['missing'] == 0 and row['bytes'] > 0 for row in rows)
                  and batch['total_bytes'] == sum(row['bytes'] for row in rows), 'Changed training tape batch')
            count += sum(row['files'] for row in rows)
            size += batch['total_bytes']
        check(t['files'] == count and t['total_bytes'] == size, 'Changed training tape totals')
        return
    import frontier_plan
    inputs = {late_plan: (634, 269_455_208), stream_plan: (649, 348_957_707),
              frontier_plan: (653, 356_049_595)}
    check(source in inputs, 'Unknown streaming predecessor')
    files, size = inputs[source]
    # retire_tapes authenticates each byte count against the local and
    # remote terminal evidence, including both complete sets of 80 tapes.
    check(all(row['launch'] == source.LAUNCH and row['committed'] is False for row in (t, i))
          and t['files'] == 480 and len(t['batches']) == 2 and 0 < t['total_bytes'] < 320 << 20
          and (source is not late_plan or t['total_bytes'] == 178_140_819)
          and i['seed'] is False and i['total_bytes'] == 2*size
          and i['slots'] == {s: dict(files=files, bytes=size, missing=0) for s in ('0', '1')},
          'Unexpected tape or input preview')


def context_space(ssh, folder, after, devices, tools, guard, budget):
    """Only after scope() proves E1047 or E1056 owns the same lease.

    The older E1010 intermediates are outside the successor's input chain.
    Its initial, measured and midpoint weights stay on the worker.
    """
    import json
    import anchor_plan
    import closed_generations as closed
    guard()
    previous = anchor_plan.TARGET.absolute()/ANCHOR_ATTEMPT
    expected = {CONTEXT: previous.parent.parent/CACHE/CACHE_ATTEMPT,
                PLACEMENT: previous.parent.parent/CONTEXT/CONTEXT_ATTEMPT}
    check(folder.parent.name in expected and after == expected[folder.parent.name]
          and not any(os.path.lexists(folder/name) for name in ('staging.json', 'deployed.json')),
          'Unexpected context staging state')
    intent = previous/'retire-window.intent.json'
    done = previous/'retire-window.done.json'
    if os.path.lexists(intent) or os.path.lexists(done):
        preview = json.loads(closed._regular(intent).read_bytes())
        result = json.loads(closed._regular(done).read_bytes())
        check(preview['launch'] == anchor_plan.LAUNCH and preview['committed'] is False
              and result == dict(preview, committed=True), 'Inspect interrupted E1010 retirement')
        return
    if int(d.execute(ssh, 'df -B1 --output=avail /tmp | tail -1')) >= LIVE_BYTES+upload_limit(folder.parent.name):
        return

    def check_owner():
        guard()
        chain = closed._handoff(previous, closed._scope(ANCHOR))
        check(chain['devices'] == closed._hash(closed._encode(devices))
              and chain['claim'] == d.digest(closed._regular(folder/'claimed.json'))
              and d.digest(closed._regular(previous/'anchor.verified.json')) ==
                  '133d8960af61744bdedf743459d31457a8eee135b043b0507fe71545896fc4b7'
              and not any(os.path.lexists(folder/name) for name in ('staging.json', 'deployed.json')),
              'Changed E1010 to E1027 handoff')
        guard()

    check_owner()
    budget.reserve(524288)
    secret, = d.credentials(tools, ['r2-checkpoints'])
    store = d.archives(ANCHOR, secret)['scratch']
    check(store.bucket == closed.BUCKET, 'Unexpected checkpoint storage')
    spec = retire_rounds.window_reader(ANCHOR).protocol()
    size = retire_rounds.handoff(ssh, previous, spec, store, devices, check_owner)
    print('Retired verified E1010 intermediates', size, flush=True)


def _pilot(folder):
    """Only these 40-round predecessors can retire under a successor's claim."""
    if folder.parent.name == RESPONSE:
        import route_plan
        return route_plan, ROUTE_ATTEMPT, ROUTE_SELECTION, 'route', 'E1174'
    if folder.parent.name == ROUTE:
        import lag_plan
        return lag_plan, LAG_ATTEMPT, LAG_SELECTION, 'lag', 'E1165'
    if folder.parent.name == SUSTAIN:
        import age_plan
        return age_plan, AGE_ATTEMPT, AGE_SELECTION, 'age', 'E1115'
    if folder.parent.name == PLACEMENT:
        import context_plan
        return context_plan, CONTEXT_ATTEMPT, CONTEXT_SELECTION, 'context', 'E1047'
    check(folder.parent.name == SWEEP, 'Unexpected pilot successor')
    import placement_plan
    return placement_plan, PLACEMENT_ATTEMPT, PLACEMENT_SELECTION, 'placement', 'E1056'


def _pilot_proof(folder, after):
    """A resumed successor must own the completed retirement and both receipts."""
    import closed_generations as closed
    source, _, _, name, label = _pilot(folder)
    intent, done = (after/f'retire-window.{s}.json' for s in ('intent', 'done'))
    preview = owner._read(intent)
    check(preview['launch'] == source.LAUNCH and preview['seed'] is False and preview['committed'] is False
          and owner._read(done) == dict(preview, committed=True), f'Inspect interrupted {label} retirement')
    paths = [folder/'selection.json', folder/'claimed.json', after/'selection.json', after/'claimed.json',
             after/'deployed.json', after/f'{name}.verified.json', after/'outbox/uploads.json', intent, done]
    return {str(p): d.digest(closed._regular(p)) for p in paths}


def _pilot_retired(folder, after):
    _, _, _, name, label = _pilot(folder)
    marker = folder/f'retired-{name}.json'
    if not any(os.path.lexists(p) for p in (marker, after/'retire-window.intent.json', after/'retire-window.done.json')):
        return False
    check(owner._read(marker) == _pilot_proof(folder, after), f'Changed {label} retirement receipts')
    return True


def placement_space(ssh, folder, after, devices, tools, guard, budget):
    """Reclaim E1010 first, then E1047 intermediates only if needed."""
    _pilot_space(ssh, folder, after, devices, tools, guard, budget, PLACEMENT)


def sweep_space(ssh, folder, after, devices, tools, guard, budget):
    """Keep E1027 staging inputs and every endpoint. Only E1056 intermediates qualify."""
    _pilot_space(ssh, folder, after, devices, tools, guard, budget, SWEEP)


def response_space(ssh, folder, after, devices, tools, guard, budget):
    """Only E1174 unscored intermediates qualify under the new claim."""
    _pilot_space(ssh, folder, after, devices, tools, guard, budget, RESPONSE)


def route_space(ssh, folder, after, devices, tools, guard, budget):
    """Retire the verified E1165 intermediates, retaining scored weights and both parents."""
    _pilot_space(ssh, folder, after, devices, tools, guard, budget, ROUTE)


def sustain_space(ssh, folder, after, devices, tools, guard, budget):
    """Only E1115 intermediates qualify. Keep all Sweep inputs and endpoints."""
    _pilot_space(ssh, folder, after, devices, tools, guard, budget, SUSTAIN)


def _pilot_space(ssh, folder, after, devices, tools, guard, budget, successor):
    import closed_generations as closed
    guard()
    source, attempt, selection, name, label = _pilot(folder)
    marker = f'retired-{name}.json'
    check(folder.parent.name == successor and after == source.TARGET.absolute()/attempt
          and not any(os.path.lexists(folder/s) for s in ('staging.json', 'deployed.json')),
          f'Unexpected {successor.split("-")[1]} staging state')
    if _pilot_retired(folder, after):
        return
    if successor == PLACEMENT:
        context_space(ssh, folder, after, devices, tools, guard, budget)
    guard()
    free = int(d.execute(ssh, 'df -B1 --output=avail /tmp | tail -1'))
    needed = LIVE_BYTES + upload_limit(successor) - free
    if needed <= 0 and successor not in (ROUTE, RESPONSE):
        return
    needed = max(0, needed)
    paths = [folder/'selection.json', after/f'{name}.verified.json', after/'outbox/uploads.json',
             *(after/(job+'.tar.gz') for job in source.SEEDS)]
    stamps = {p: retire_tapes._stamp(closed._regular(p)) for p in paths}

    def check_owner():
        guard()
        check(d.digest(closed._regular(after/'selection.json')) == selection
              and d.digest(closed._regular(after/'claimed.json')) == d.digest(closed._regular(folder/'claimed.json'))
              == shared_failed.PINS['claimed.json']
              and owner._read(after/'deployed.json') == dict(key=source.LAUNCH, devices=devices, attempt=after.name)
              and all(retire_tapes._stamp(p) == stamp for p, stamp in stamps.items())
              and not any(os.path.lexists(folder/s) for s in ('staging.json', 'deployed.json', marker)),
              f'Changed {label} handoff')
        guard()

    check_owner()
    budget.reserve(524288)
    secret, = d.credentials(tools, ['r2-checkpoints'])
    store = d.archives(source.TARGET.name, secret)['scratch']
    check(store.bucket == closed.BUCKET, 'Unexpected checkpoint storage')
    spec = retire_rounds.window_reader(source.TARGET.name).protocol()
    size = retire_rounds.handoff(ssh, after, spec, store, devices, check_owner, minimum_bytes=needed)
    check_owner()
    _save(folder/marker, _pilot_proof(folder, after))
    print('Retired verified', label, 'intermediates', size, flush=True)


def prepare(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget):
    guard()
    source, report = scope(folder, key, after, receipt, lease['id'])
    if folder.parent.name in (TEMPO, CREDIT, ANCHOR, CACHE, CONTEXT, PLACEMENT, SWEEP, AGE, SUSTAIN, ROUTE):
        # Only the guarded pilot-specific paths may act
        # before the caller measures space for both learners and uploads.
        guard()
        return
    complete = folder/'retired-predecessor.json'
    staging = [folder/name for name in ('staging.json', 'deployed.json')]
    stream = receipt.with_suffix('.stream')
    token = owner._read(stream)
    evidence = [folder/'selection.json', folder/'claimed.json', after/'selection.json',
                after/'deployed.json', after/report, after/'outbox/uploads.json',
                *(after/(job+'.tar.gz') for job in source.SEEDS)]
    if folder.parent.name in (LAG, MIXED):
        import closed_generations as closed
        evidence.extend((after/'claimed.json', after/'campaign.log'))
        check(d.digest(closed._regular(after/'claimed.json')) == d.digest(closed._regular(folder/'claimed.json'))
              == shared_failed.PINS['claimed.json']
              and owner._read(after/'deployed.json') == dict(key=source.LAUNCH, devices=devices, attempt=after.name),
              'Changed predecessor lease or deployment')
    # These predecessors already retire unmeasured checkpoints with each
    # verified generation. Never schedule another pass over those weights.
    online = folder.parent.name in (RELAY, STRIDE, FORECAST, LAG, MIXED)
    copies = [tuple(folder/f'{source.TARGET.name}.{label}.{stage}.json' for stage in ('preview', 'done'))
              for label in ('tapes', 'inputs')]
    receipts = copies if online else [(after/'retire-window.intent.json', after/'retire-window.done.json'), *copies]

    if folder.parent.name in (STRIDE, FORECAST, LAG):
        evidence.extend(folder.parent/name for name in ('origins.json', 'jobs.json', 'files.json', 'lanes.json'))

    def proof():
        paths = list(evidence)
        for first, last in receipts:
            preview = owner._read(first)
            check(preview['committed'] is False and preview['launch'] == source.LAUNCH
                  and owner._read(last) == dict(preview, committed=True), 'Unconfirmed retirement')
            paths.extend((first, last))
        return dict(launch=key, devices=devices, files={str(p): d.digest(p) for p in paths})

    if os.path.lexists(complete) or any(map(os.path.lexists, staging)):
        check(owner._read(complete) == proof(), 'Changed stream space receipts')
        return
    follow.unstarted(folder, key, after)
    check(not any(os.path.lexists(p) for pair in receipts for p in pair), 'Inspect interrupted retirement')
    stamps = {p: retire_tapes._stamp(p) for p in [stream, receipt, *evidence]}

    def verify():
        guard()
        owner._owner(receipt, token, folder)
        check(token['lease'] == lease and d.v.watching(receipt)
              and ssh.get_transport().get_remote_server_key().fingerprint == token['host']
              and d.devices(ssh, lease['gpu']) == devices
              and all(retire_tapes._stamp(p) == s for p, s in stamps.items())
              and not any(map(os.path.lexists, [complete, *staging])), 'Lost stream ownership')
        guard()

    verify()
    if not online:
        spec = follow.retirement_plan(after, (), source.LAUNCH)
    budget.reserve(8_388_608)
    secret, = d.credentials(tools, ['r2-checkpoints'])
    archive = d.archives(source.TARGET.name, secret)['scratch']
    if folder.parent.name in (LAG, MIXED):
        check(archive.bucket == closed.BUCKET, 'Unexpected checkpoint storage')
    args = ssh, after, source.LAUNCH, archive
    calls = dict(tapes=partial(retire_tapes.retire, *args, devices=devices, guard=verify, report=after/report),
                 inputs=partial(retire_sequence.closed_inputs, *args, seed=False, guard=verify))
    previews = {name: call() for name, call in calls.items()}
    inventory(previews, source)
    before = int(d.execute(ssh, 'df -B1 --output=avail /tmp | tail -1'))
    required = LIVE_BYTES + upload_limit(folder.parent.name)
    remaining_weights = 0 if online else 148*29_000_000
    check(before+sum(row['total_bytes'] for row in previews.values())+remaining_weights >= required,
          'Insufficient eligible duplicates')
    print('Verified terminal pair and eligible duplicates, free bytes', before, flush=True)
    for name, (first, _) in zip(calls, copies, strict=True):
        _save(first, previews[name])
        stamps[first] = retire_tapes._stamp(first)
    if not online:
        size = retire_rounds.handoff(ssh, after, spec, archive, devices, verify)
        print('Retired unscored intermediate states', size, flush=True)
    for (name, call), (_, last) in zip(calls.items(), copies, strict=True):
        verify()
        budget.reserve(0)
        result = call(preview=previews[name])
        check(result == dict(previews[name], committed=True), 'Changed removal receipt')
        _save(last, result)
        print('Retired verified worker copies', name, result['total_bytes'], flush=True)
    verify()
    _save(complete, proof())
    print('Free bytes after cleanup', d.execute(ssh, 'df -B1 --output=avail /tmp | tail -1'), flush=True)
