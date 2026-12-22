"""Run a Scratch study or fixed replay after its pinned predecessor on the retained lease.

The operator starts one process per group. Use --run only after CPU recovery
has passed. This launcher cannot create, switch, renew or end a rental.
"""
import argparse
import json
import os
from pathlib import Path
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cloud_traffic
import lean_plan
import peer_plan
import peer_results
import stream_follow as follow
from stream_follow import check


def predecessor(group):
    if group == 'route':
        import lag_plan
        return lag_plan.TARGET, lag_plan.LAUNCH, 'lag.verified.json'
    if group == 'lag':
        import sustain_plan
        return sustain_plan.TARGET, sustain_plan.LAUNCH, 'sustain.verified.json'
    if group == 'sustain':
        import age_plan
        return age_plan.TARGET, age_plan.LAUNCH, 'age.verified.json'
    if group == 'age':
        import sweep_plan
        return sweep_plan.TARGET, sweep_plan.LAUNCH, 'sweep.verified.json'
    if group == 'sweep':
        import placement_plan
        return placement_plan.TARGET, placement_plan.LAUNCH, 'placement.verified.json'
    if group == 'placement':
        import context_plan
        return context_plan.TARGET, context_plan.LAUNCH, 'context.verified.json'
    if group == 'context':
        import cache_plan
        return cache_plan.TARGET, cache_plan.LAUNCH, 'cache.verified.json'
    if group == 'cache':
        import anchor_plan
        return anchor_plan.TARGET, anchor_plan.LAUNCH, 'anchor.verified.json'
    if group == 'anchor':
        import credit_live_plan
        return credit_live_plan.TARGET, credit_live_plan.LAUNCH, 'credit.verified.json'
    if group == 'credit':
        import tempo_plan
        return tempo_plan.TARGET, tempo_plan.LAUNCH, 'tempo.verified.json'
    if group == 'tempo':
        import forecast_plan
        return forecast_plan.TARGET, forecast_plan.LAUNCH, 'forecast.verified.json'
    if group == 'forecast':
        import stride_plan
        return stride_plan.TARGET, stride_plan.LAUNCH, 'stride.verified.json'
    if group == 'stride':
        import relay_plan
        return relay_plan.TARGET, relay_plan.LAUNCH, 'relay.verified.json'
    if group == 'relay':
        import circuit_plan
        return circuit_plan.TARGET, circuit_plan.LAUNCH, 'circuit.verified.json'
    if group == 'circuit':
        import frontier_plan
        return frontier_plan.TARGET, frontier_plan.LAUNCH, 'frontier.verified.json'
    if group == 'frontier':
        import stream_plan
        return stream_plan.TARGET, stream_plan.LAUNCH, 'stream.verified.json'
    if group == 'stream':
        import late_plan
        return late_plan.TARGET, late_plan.LAUNCH, 'late.verified.json'
    if group == 'late':
        import interaction_plan
        return interaction_plan.TARGET, interaction_plan.LAUNCH, 'interaction.verified.json'
    if group == 'interaction':
        import menu_cost_plan
        return menu_cost_plan.TARGET, menu_cost_plan.LAUNCH, 'cost.verified.json'
    if group == 'cost':
        import balance_plan
        return balance_plan.TARGET, balance_plan.LAUNCH, 'balance.verified.json'
    if group == 'balance':
        import mechanics_plan
        return mechanics_plan.TARGET, mechanics_plan.LAUNCH, 'mechanics.verified.json'
    if group == 'mechanics':
        import shared_retry_plan
        return shared_retry_plan.TARGET, shared_retry_plan.LAUNCH, 'shared.verified.json'
    if group == 'shared-retry':
        import shared_plan
        return shared_plan.TARGET, shared_plan.LAUNCH, 'campaign.log'
    if group == 'shared':
        import range_plan
        return range_plan.TARGET, range_plan.LAUNCH, 'range.verified.json'
    if group == 'range':
        import encoder_graph_plan
        return encoder_graph_plan.TARGET, encoder_graph_plan.LAUNCH, 'encoder.verified.json'
    if group == 'encoder':
        import union_plan
        return union_plan.TARGET, union_plan.LAUNCH, 'union.verified.json'
    if group == 'union':
        import tiling_plan
        return tiling_plan.TARGET, tiling_plan.LAUNCH, 'tiling.verified.json'
    if group == 'tiling':
        import readout_plan
        return readout_plan.TARGET, readout_plan.LAUNCH, 'readout.verified.json'
    if group == 'readout':
        import streams_plan
        return streams_plan.TARGET, streams_plan.LAUNCH, 'streams.verified.json'
    if group == 'streams':
        import baseline_plan
        return baseline_plan.TARGET, baseline_plan.LAUNCH, 'baseline.verified.json'
    if group == 'baseline':
        import phase_weight_plan
        return phase_weight_plan.TARGET, phase_weight_plan.LAUNCH, 'phase.verified.json'
    if group == 'phase':
        import group_plan
        return group_plan.TARGET, group_plan.LAUNCH, 'group.verified.json'
    if group == 'group':
        import switch_plan
        return switch_plan.TARGET, switch_plan.LAUNCH, 'switch.verified.json'
    if group == 'switch':
        import span_plan
        return span_plan.TARGET, span_plan.LAUNCH, 'span.verified.json'
    if group == 'ab':
        return lean_plan.TARGET, lean_plan.LAUNCH, 'lean.verified.json'
    check(group in ('cd', 'span'), 'Unknown group')
    earlier = peer_plan.study('cd' if group == 'span' else 'ab')
    return earlier.TARGET, earlier.LAUNCH, 'peer.verified.json'


def room(receipt):
    """Conservative admission. The actual uploader books each transfer separately."""
    ledger = receipt.with_suffix('.traffic.json')
    check(ledger.is_file() and not ledger.is_symlink(), 'Missing transfer history')
    budget = cloud_traffic.TransferBudget(receipt)
    return budget.max_bytes - budget.reserve(0)


def rejected_readout(earlier):
    """The independent E599 training consumes no E593 model or timing."""
    from stream_queue import READOUT_LAUNCH, READOUT_REJECTIONS
    import readout_plan
    log = earlier/'campaign.log'
    check(earlier.parent == readout_plan.TARGET.resolve() and not log.is_symlink()
          and readout_plan.build(check=True)['launch'] == READOUT_LAUNCH
          and json.loads((earlier/'deployed.json').read_bytes())['key'] == READOUT_LAUNCH,
          'Wrong rejected readout deployment')
    lines = log.read_text().splitlines()
    check(lines[:2] == ['dual plan '+earlier.parent.name+' '+READOUT_LAUNCH, 'attempt '+str(earlier)]
          and not list(earlier.glob('*.tar.gz')) and not list(earlier.glob('*.freezing'))
          and not any(' completed ' in line or ' backed up ' in line for line in lines),
          'Conflicting readout evidence')
    for name, sha in READOUT_REJECTIONS.items():
        path = earlier/(name+'.failed.log')
        check(path.resolve(strict=True) == path and path.is_file() and follow.d.digest(path) == sha
              and sum(line.startswith('worker exit '+name+' 1 ') for line in lines) == 1
              and any(line.startswith('rejected '+name+' '+sha+' ') for line in lines),
              'Missing failed readout evidence')
    return True


def signed_off(group, earlier, filename, *, recover_probe=False):
    if group == 'shared-retry':
        import shared_failed
        return shared_failed.captured(earlier)
    path = earlier/filename
    recovered = None
    if group in ('interaction', 'late') and recover_probe and not os.path.lexists(path):
        # stream_follow can reattach after a local backup failure and drain
        # the R2 journal without running the original peer_follow reporter.
        # Only the successor's post-idle probe may recover the missing report.
        if group == 'late':
            import interaction_results as prior
            pair = ['interaction-a', 'interaction-b']
        else:
            import menu_cost_results as prior
            pair = ['cost-a', 'cost-b']
        root, launch, proof = predecessor(group)
        check(filename == proof and earlier.parent == root.resolve(strict=True)
              and earlier.resolve(strict=True) == earlier and earlier.is_dir()
              and prior.protocol().launch == launch, 'Wrong paired recovery target')
        recovered = prior.report(earlier)
        check(recovered['games_per_arm'] == {'16': 6912, '40': 17280}
              and [d['job'] for d in recovered['devices']] == pair,
              'Incomplete reattached pair')
        save(path, recovered, exclusive=True)
    if group == 'range' and recover_probe and not os.path.lexists(path):
        # The original E631 waiter may still have its live-source checker
        # loaded. Recover only its missing report, after the publication grace.
        import encoder_report
        root, launch, proof = predecessor(group)
        check(filename == proof and earlier.parent == root.resolve(strict=True)
              and earlier.resolve(strict=True) == earlier and earlier.is_dir(),
              'Wrong encoder recovery target')
        recovered = encoder_report.report(earlier)
        check(recovered['pins']['launch'] == launch and len(recovered['devices']) == 2
              and set(recovered['archives']) == set(encoder_report.JOBS), 'Incomplete encoder benchmark')
        if not os.path.lexists(path):
            save(path, recovered, exclusive=True)
            print('Recovered E631 report from both verified terminal archives', flush=True)
    if not path.exists():
        if group == 'tiling' and len(list(earlier.glob('readout-593-*.failed.log'))) == 2:
            check(not path.is_symlink() and rejected_readout(earlier), 'Invalid failed readout')
            print('Both E593 measurements rejected. No performance or model promoted.', flush=True)
            return True
        if group == 'ab' and recover_probe:
            # E532 publishes a positive result only for a numerically exact
            # replay. Verify its two closed archives independently if that
            # result is absent. Neither the kernel nor its output feeds E541.
            import lean_results
            data = lean_results.report(earlier)
            check(data['pins']['launch'] == lean_plan.LAUNCH and len(data['devices']) == 2,
                  'Incomplete predecessor benchmark')
            print('Verified independent benchmark handoff, exact:', data['exact'], flush=True)
            return True
        return False
    check(path.resolve(strict=True) == path and path.is_file(), 'Unexpected predecessor receipt')
    data = json.loads(path.read_bytes())
    if group in ('relay', 'stride', 'forecast', 'tempo', 'credit', 'anchor', 'cache', 'context', 'placement', 'sweep', 'age', 'sustain', 'lag', 'route'):
        if group == 'route':
            import lag_results as previous
        elif group == 'lag':
            import sustain_results as previous
        elif group == 'sustain':
            import age_results as previous
        elif group == 'age':
            import sweep_results as previous
        elif group == 'sweep':
            import placement_results as previous
        elif group == 'placement':
            import context_results as previous
        elif group == 'context':
            import cache_results as previous
        elif group == 'cache':
            import anchor_results as previous
        elif group == 'anchor':
            import credit_results as previous
        elif group == 'credit':
            import tempo_results as previous
        elif group == 'tempo':
            import forecast_results as previous
        elif group == 'forecast':
            import stride_results as previous
        elif group == 'stride':
            import relay_results as previous
        else:
            import circuit_results as previous
        root, launch, proof = predecessor(group)
        check(filename == proof and earlier.parent == root.resolve(strict=True)
              and earlier.resolve(strict=True) == earlier and previous.protocol().launch == launch
              and data == json.loads(json.dumps(previous.report(earlier), allow_nan=False)),
              'Changed predecessor proof for '+group)
        return True
    if group in ('interaction', 'late') and recovered is not None:
        check(json.dumps(data, sort_keys=True, allow_nan=False) ==
              json.dumps(recovered, sort_keys=True, allow_nan=False), 'Changed paired result')
    if group in ('readout', 'tiling', 'encoder', 'range'):
        # These benchmarks store only timing and verification records.
        # Rebuild the summary from both terminal archives and the monitor.
        if group == 'range':
            import encoder_report as benchmark
        elif group == 'encoder':
            import union_report as benchmark
        elif group == 'tiling':
            import readout_report as benchmark
        else:
            import streams_report as benchmark
        expected = recovered if recovered is not None else benchmark.report(earlier)
        check(json.dumps(data, sort_keys=True, allow_nan=False) == json.dumps(expected, sort_keys=True, allow_nan=False),
              'Changed '+{'tiling': 'readout', 'readout': 'stream', 'encoder': 'union',
                          'range': 'encoder'}[group]+' benchmark receipt')
        return True
    if group in ('switch', 'group', 'phase', 'baseline', 'streams', 'union', 'shared',
                 'mechanics', 'balance', 'cost', 'interaction', 'late', 'stream', 'frontier', 'circuit'):
        import heads_replicates
        if group in ('mechanics', 'balance', 'cost', 'interaction', 'late', 'stream', 'frontier', 'circuit'):
            import retire_rounds
            expected, _, proof = predecessor(group)
            check(earlier.parent == expected.resolve(strict=True) and filename == proof,
                  'Wrong shared PPO predecessor')
            reader = retire_rounds.window_reader(expected.name)
            ages = (16, 40)
        elif group == 'shared':
            import range_results as reader
            ages = (120, 240)
        elif group == 'switch':
            import span_results as reader
            ages = (120, 240)
        elif group == 'group':
            import switch_results as reader
            ages = (16, 40)
        elif group == 'phase':
            import group_results as reader
            ages = (16, 40)
        elif group == 'baseline':
            import phase_weight_results as reader
            ages = (16, 40)
        elif group == 'union':
            import tiling_results as reader
            ages = (16, 40)
        else:
            import baseline_results as reader
            ages = (16, 40)
        spec = reader.protocol()
        terminal = heads_replicates.receipts(earlier/'campaign.log', earlier, study=spec)
        per_arm = group in ('phase', 'baseline', 'streams', 'union', 'mechanics', 'balance', 'cost', 'interaction', 'late')
        counts = 'games_per_arm' if per_arm else 'games_per_seed'
        check(data[counts] == {str(n): n*432 for n in ages}
              and [item['job'] for item in data['devices']] == list(spec.seeds)
              and all(item['archive'] == terminal[item['job']]
                      and (earlier/(item['job']+'.tar.gz')).resolve(strict=True) == earlier/(item['job']+'.tar.gz')
                      and follow.d.digest(earlier/(item['job']+'.tar.gz')) == item['archive']
                      and set(item['training']) == {'lane0', 'lane1'}
                      and all(lane['games'] == ages[-1]*432 and lane['updates'] == ages[-1]
                              for lane in item['training'].values()) for item in data['devices']),
              f'Expected two verified {ages[-1]*2}-update continuations')
        return True
    if group == 'ab':
        check(data['exact'] is True and data['pins']['launch'] == lean_plan.LAUNCH,
              'Previous benchmark did not reproduce its control')
    else:
        jobs = {'cd': ['peer-a', 'peer-b'], 'span': ['peer-c', 'peer-d']}
        check(group in jobs and [d['job'] for d in data['devices']] == jobs[group]
              and data['balanced'] is False and data['games_per_arm']['40'] == 34560,
              'Expected both finished predecessor pairs')
        # The two-phase retirement reader validates the actual local and R2
        # terminal files again under the exclusive successor claim.
    return True


def save(target, value, *, exclusive=False):
    tmp = target.with_suffix('.recovery.partial' if exclusive else '.partial')
    with tmp.open('x') as out:
        json.dump(value, out, allow_nan=False)
        out.flush()
        os.fsync(out.fileno())
    if exclusive:
        # A slow original reporter can win the race. Never replace its file.
        try:
            if os.name == 'nt':
                tmp.rename(target)  # Windows rename refuses an existing destination.
            else:
                os.link(tmp, target)
        except FileExistsError:
            pass  # The caller reads it back and compares the entire report.
        finally:
            tmp.unlink(missing_ok=True)
    else:
        tmp.rename(target)


def admit(group, receipt, lease):
    """Preserve rolling transfer and lease gates across the longer continuation."""
    vast = follow.d.v
    now = time.time()
    if vast.project_deadline(receipt, lease) <= now + 3900:
        return False
    large = ('range', 'circuit', 'relay', 'stride', 'forecast', 'tempo', 'credit', 'anchor', 'cache', 'context', 'placement', 'sweep', 'age', 'sustain', 'lag', 'route', 'response', 'grow', 'mixed', 'reach', 'stitch', 'ascent', 'summit', 'traverse', 'advance', 'voyage', 'sequence', 'unroll', 'outlook', 'cadence', 'forkfirst', 'forksecond')
    if group != 'span' and group not in large:
        return room(receipt) >= 1_750_000_000
    if room(receipt) < (10_000_000_000 if group in large else 8_500_000_000):
        return False
    # Check five hours of headroom before the first update. This estimate
    # grants no extension. The original watchdog alone can renew the lease.
    vast.day_reservation(receipt.parent.parent.parent, now, 300, lease['hourly_limit'], gpus=2)
    return True


def waiting_files(folder, identity):
    """Only an unclaimed waiter can reuse its selection and original lock inode."""
    check(folder.is_dir() and not folder.is_symlink() and folder.resolve(strict=True) == folder
          and {p.name for p in folder.iterdir()} == {'selection.json', 'uploads.lock'},
          'Expected only the original selection and lock')
    pin, lock = folder/'selection.json', folder/'uploads.lock'
    check(all(p.is_file() and not p.is_symlink() and p.resolve(strict=True) == p and p.stat().st_nlink == 1
              for p in (pin, lock)) and lock.stat().st_size == 0
          and pin.read_bytes() == json.dumps(identity, allow_nan=False).encode(),
          'Changed waiter, predecessor or lease')
    return tuple((s.st_dev, s.st_ino) for s in (folder.stat(), pin.stat(), lock.stat()))


def prepare_successor(plan, build, after, proof, group):
    """Build only from reviewed pins and a reproduced predecessor in this process."""
    check(not os.path.lexists(plan.TARGET) and plan.PLAN and plan.LAUNCH,
          'Expected a new sealed successor')
    check(signed_off(group, after, proof), 'Missing verified predecessor')
    result = build(deals=True)
    check((result['plan'], result['launch']) == (plan.PLAN, plan.LAUNCH)
          and build(check=True, deals=True) == result, 'Changed prepared package')
    print('Checked successor', group, 'files', result['files'], 'bytes', result['bytes'], flush=True)


def launch(group, folder, after, receipt, instance, tools, *, run=False, resume_wait=False, retry_preflight=False,
           retry_after_retirement=False, prepare=False):
    check(not prepare or (group in ('relay', 'stride', 'forecast') and
                           not (resume_wait or retry_preflight or retry_after_retirement)),
          'Prepare requires a fresh continuation')
    # Load the phase readers alongside their timing API, before a long wait or run.
    # Source updates during E763 otherwise mixed two timing versions at exit.
    import curve_activity
    import curve_traffic

    folder, after, receipt = folder.absolute(), after.absolute(), receipt.absolute()
    check(not retry_after_retirement or (group == 'union' and not resume_wait and not retry_preflight),
          'Only the inspected E606 successor may retry after retirement')
    retry = retry_preflight or retry_after_retirement
    check(not retry_preflight or (not resume_wait and group in ('phase', 'baseline', 'streams', 'union')),
          'Only a reviewed, claimed paired study may retry retirement preflight')
    check(not resume_wait or group in ('group', 'streams', 'tiling', 'union', 'range', 'shared', 'interaction',
                                       'late', 'stream', 'frontier', 'circuit', 'relay', 'stride', 'forecast', 'tempo', 'credit', 'anchor', 'cache', 'context', 'placement', 'sweep', 'age', 'sustain', 'lag', 'route'),
          'Only reviewed, unclaimed waiters can reload their plans')
    if group == 'route':
        import route_plan as plan
        import route_results as reader
        protocol, build = reader.protocol, plan.build
    elif group == 'lag':
        import lag_plan as plan
        import lag_results as reader
        protocol, build = reader.protocol, plan.build
    elif group == 'sustain':
        # E1115 returns the worker. E1100 supplies all four optimizers.
        import sustain_plan as plan
        import sustain_results as reader
        protocol, build = reader.protocol, plan.build
    elif group == 'age':
        # E1100 returns the lease. Only the two lower-rate E1027 endpoints train.
        import age_plan as plan
        import age_results as reader
        protocol, build = reader.protocol, plan.build
    elif group == 'sweep':
        # E1056 returns the worker. E1027 supplies all four optimizers.
        import sweep_plan as plan
        import sweep_results as reader
        protocol, build = reader.protocol, plan.build
    elif group == 'placement':
        # E1047 returns the lease. Reuse only its two original E991 parents.
        import placement_plan as plan
        import placement_results as reader
        protocol, build = reader.protocol, plan.build
    elif group == 'context':
        # E1027 returns the lease. E991 supplied both low-rate optimizers.
        import context_plan as plan
        import context_results as reader
        protocol, build = reader.protocol, plan.build
    elif group == 'cache':
        # The lease follows E1010. Only the four E991 endpoints provide training state.
        import cache_plan as plan
        import cache_results as reader
        protocol, build = reader.protocol, plan.build
    elif group == 'anchor':
        # Use the retained lease after E991 and the signed E900 weights.
        import anchor_plan as plan
        import anchor_results as reader
        protocol, build = reader.protocol, plan.build
    elif group == 'credit':
        # The lease follows E983. Its pilot policies are never training parents.
        import credit_live_plan as plan
        import credit_results as reader
        protocol, build = reader.protocol, plan.build
    elif group == 'tempo':
        # The lease follows E907. Build the signed E900 fork separately.
        import tempo_plan as plan
        import tempo_results as reader
        protocol, build = reader.protocol, plan.build
    elif group == 'forecast':
        from functools import partial
        import forecast_plan as plan
        import forecast_results as reader
        protocol, build = reader.protocol, partial(plan.build, after)
    elif group == 'stride':
        from functools import partial
        import stride_plan as plan
        import stride_results as reader
        protocol, build = reader.protocol, partial(plan.build, after)
    elif group == 'relay':
        from functools import partial
        import relay_plan as plan
        import relay_results as reader
        protocol, build = reader.protocol, partial(plan.build, after)
    elif group == 'circuit':
        from functools import partial
        import circuit_plan as plan
        import circuit_results as reader
        protocol, build = reader.protocol, partial(plan.build, after)
    elif group == 'frontier':
        import frontier_plan as plan
        import frontier_results as reader
        protocol, build = reader.protocol, plan.build
    elif group == 'stream':
        import stream_plan as plan
        import stream_curve_results as reader
        protocol, build = reader.protocol, plan.build
    elif group == 'late':
        import late_plan as plan
        import late_results as reader
        protocol, build = reader.protocol, plan.build
    elif group == 'interaction':
        import interaction_plan as plan
        import interaction_results as reader
        protocol, build = reader.protocol, plan.build
    elif group == 'cost':
        import menu_cost_plan as plan
        import menu_cost_results as reader
        protocol, build = reader.protocol, plan.build
    elif group == 'balance':
        import balance_plan as plan
        import balance_results as reader
        protocol, build = reader.protocol, plan.build
    elif group == 'mechanics':
        import mechanics_plan as plan
        import mechanics_results as reader
        protocol, build = reader.protocol, plan.build
    elif group == 'shared-retry':
        from functools import partial
        import shared_retry_plan as plan
        import shared_results as reader
        protocol = partial(reader.protocol, study=plan, root=plan.TARGET.name)
        build = plan.build
    elif group == 'shared':
        import shared_plan as plan
        import shared_results as reader
        protocol, build = reader.protocol, plan.build
    elif group == 'range':
        import range_plan as plan
        import range_results as reader
        protocol, build = reader.protocol, plan.build
    elif group == 'encoder':
        import encoder_graph_plan as plan
        import encoder_report as reader
        protocol, build = None, plan.build
    elif group == 'union':
        import union_plan as plan
        import union_report as reader
        protocol, build = None, plan.build
    elif group == 'tiling':
        import tiling_plan as plan
        import tiling_results as reader
        protocol, build = reader.protocol, plan.build
    elif group == 'readout':
        import readout_plan as plan
        import readout_report as reader
        protocol, build = None, plan.build
    elif group == 'streams':
        import streams_plan as plan
        import streams_report as reader
        # This fixed replay has no training protocol. Its builder checks
        # both E470 input pins and the E578 dual launch signature.
        protocol, build = None, plan.build
    elif group == 'baseline':
        import baseline_plan as plan
        import baseline_results as reader
        protocol, build = reader.protocol, plan.build
    elif group == 'phase':
        import phase_weight_plan as plan
        import phase_weight_results as reader
        protocol, build = reader.protocol, plan.build
    elif group == 'group':
        import group_plan as plan
        import group_results as reader
        protocol, build = reader.protocol, plan.build
    elif group == 'switch':
        import switch_plan as plan
        import switch_results as reader
        protocol, build = reader.protocol, plan.build
    elif group == 'span':
        import span_plan as plan
        import span_results as reader
        protocol, build = reader.protocol, plan.build
    else:
        from functools import partial
        reader = peer_results
        plan = peer_plan.study(group)
        protocol, build = partial(reader.protocol, group), partial(peer_plan.build, group)
    expected, previous, proof = predecessor(group)
    lease = json.loads(receipt.read_bytes())
    d = follow.d

    def safe():
        check(lease['id'] == instance and lease['gpus'] == 2 and d.v.DAILY_LIMIT == 30
              and d.lease.available(receipt, lease) and d.v.watching(receipt)
              and not any(receipt.with_suffix(s).exists() for s in
                          ('.repair', '.interrupted', '.closing', '.closed'))
              and json.loads(receipt.read_bytes()) == lease, 'Unexpected or unavailable worker')

    safe()
    check((resume_wait or retry or not os.path.lexists(folder)) and folder.parent == plan.TARGET.resolve()
          and after.resolve(strict=True) == after and receipt.resolve(strict=True) == receipt
          and after.parent == expected.resolve() and (protocol is None or plan.LAUNCH == protocol().launch),
          'Wrong project or plans')
    prior = follow.predecessor(folder, receipt, instance, after)
    check(prior['plan'] == previous, 'Wrong predecessor plan')
    if group == 'route':
        import stream_space
        check(after.name == stream_space.LAG_ATTEMPT and prior['sha256'] == stream_space.LAG_SELECTION,
              'Expected the selected E1165 waiter')
        # A dry preflight checks packages only. No waiter until both E1158
        # devices have demonstrated parity and positive warm savings.
        if run:
            import route_admission
            route_admission.admission()
    if group == 'lag':
        import stream_space
        check(after.name == stream_space.SUSTAIN_ATTEMPT and prior['sha256'] == stream_space.SUSTAIN_SELECTION,
              'Expected the selected E1148 waiter')
    if group == 'sustain':
        import stream_space
        check(after.name == stream_space.AGE_ATTEMPT and prior['sha256'] == stream_space.AGE_SELECTION,
              'Expected the selected E1115 waiter')
    if group == 'age':
        import stream_space
        check(after.name == stream_space.SWEEP_ATTEMPT and prior['sha256'] == stream_space.SWEEP_SELECTION,
              'Expected the selected E1100 waiter')
    if group == 'sweep':
        import stream_space
        check(after.name == stream_space.PLACEMENT_ATTEMPT and prior['sha256'] == stream_space.PLACEMENT_SELECTION,
              'Expected the selected E1056 waiter')
    if group == 'placement':
        import stream_space
        check(after.name == stream_space.CONTEXT_ATTEMPT and prior['sha256'] == stream_space.CONTEXT_SELECTION,
              'Expected the selected E1047 waiter')
    # Catch a mismatched ancestor (including worker line endings on Windows)
    # before allocating the retained worker or retiring any old files.
    if group in ('relay', 'stride', 'forecast', 'tempo', 'credit', 'anchor', 'cache', 'context', 'placement', 'sweep', 'age', 'sustain', 'lag', 'route'):
        follow.check_bases(folder, receipt, instance, after, prior)
    if group == 'shared-retry':
        check(signed_off(group, after, proof), 'Expected failed E721 handoff')
    if prepare:
        prepare_successor(plan, build, after, proof, group)
        safe()
    identity = dict(follow.selection(folder, receipt, plan.LAUNCH, instance), after=prior)
    if resume_wait:
        original = waiting_files(folder, identity)
    if not prepare:
        check(build(check=True)['launch'] == plan.LAUNCH, 'Changed worker package')
    sequence = follow.sequence(folder, plan.LAUNCH, after, ())
    print('Verified', group, 'raw transfer headroom', room(receipt), flush=True)
    if retry_preflight:
        follow.unstarted(folder, plan.LAUNCH, after)
        follow.pin_sequence(sequence, receipt, instance, write=False)
    if retry_after_retirement:
        follow.retired_union(folder, plan.LAUNCH, after, receipt, instance, previous)
        check(admit(group, receipt, lease) and signed_off(group, after, proof),
              'Insufficient headroom or missing E599 evidence')
    if not run:
        if resume_wait:
            follow.pin_sequence(sequence, receipt, instance, write=False)
        return
    if resume_wait:
        check(waiting_files(folder, identity) == original, 'Waiter changed during validation')
    elif not retry:
        folder.mkdir()
    with follow._claim(folder) as lock:
        if resume_wait:
            check(waiting_files(folder, identity) == original
                  and os.path.samestat(os.fstat(lock.fileno()), (folder/'uploads.lock').stat()),
                  'Waiter changed before claim')
        follow.pin_sequence(sequence, receipt, instance, write=not (resume_wait or retry))
        if retry:
            safe()
            check(admit(group, receipt, lease) and signed_off(group, after, proof),
                  'Insufficient headroom or missing prior evidence for retry')
        else:
            follow.wait_turn(folder, receipt, instance, after)
            d.queue.wait_for_idle(receipt, folder.parent)
            print('Waiting for prior evidence and sufficient lease and bandwidth', flush=True)
            deadline = time.monotonic()+90
            while True:
                safe()
                check(receipt.with_suffix('.idle').is_file() and not os.path.lexists(receipt.with_suffix('.stream')),
                      'Lost handoff')
                if admit(group, receipt, lease) and signed_off(group, after, proof, recover_probe=time.monotonic() >= deadline):
                    break
                time.sleep(20)
        if resume_wait:
            check(waiting_files(folder, identity) == original, 'Waiter changed during handoff')
        follow.pin_sequence(sequence, receipt, instance, write=False)
        # E532 has no training weights. E542 retires superseded weights online.
        follow.run(folder, receipt, plan.LAUNCH, instance, tools, after=after, quoted=True, retry_preflight=retry_preflight,
                   **({'retry_after_retirement': True} if retry_after_retirement else {}),
                   retire_window=previous if group in ('cd', 'span', 'group', 'phase', 'baseline', 'streams', 'union') else None)

    result = reader.report(folder)
    if group in ('circuit', 'relay', 'stride', 'credit', 'cache', 'sweep', 'sustain'):
        save(folder/(group+'.verified.json'), result)
        print('Verified four 240-update continuations. Score the retained checkpoints offline.', flush=True)
        return
    if group == 'late':
        save(folder/'late.verified.json', result)
        print('Verified delayed switch and paired controls', flush=True)
        return
    if group in ('streams', 'readout', 'union', 'encoder'):
        save(folder/(group+'.verified.json'), result)
        print('Verified GPU comparison', group, result['combined'], flush=True)
        return
    prefix = group if group in ('switch', 'span', 'group', 'phase', 'baseline', 'tiling', 'range',
                                'shared', 'mechanics', 'balance', 'cost', 'interaction', 'stream', 'frontier', 'circuit',
                                'forecast', 'tempo', 'credit', 'anchor', 'cache', 'context', 'placement', 'sweep', 'age', 'sustain', 'lag', 'route') else 'peer'
    if group == 'shared-retry':
        prefix = 'shared'
    save(folder/(prefix+'.verified.json'), result)
    if group == 'cd':
        devices = peer_results.report(after)['devices'] + result['devices']
        save(folder/'peer.combined.json', peer_results.summarize(devices, ('ab', 'cd')))
    print('Verified', group, result['pooled'], flush=True)
    if result['pooled']:
        save(folder/(prefix+'.activity.json'), curve_activity.report(folder, result))
        save(folder/(prefix+'.traffic.json'), curve_traffic.report(folder, result))


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('group', choices=('ab', 'cd', 'span', 'switch', 'group', 'phase', 'baseline', 'streams',
                                     'readout', 'tiling', 'union', 'encoder', 'range', 'shared', 'shared-retry',
                                     'mechanics', 'balance', 'cost', 'interaction', 'late', 'stream', 'frontier', 'circuit', 'relay', 'stride', 'forecast', 'tempo', 'credit', 'anchor', 'cache', 'context', 'placement', 'sweep', 'age', 'sustain', 'lag', 'route'))
    p.add_argument('folder', type=Path)
    p.add_argument('--after', type=Path, required=True)
    p.add_argument('--receipt', type=Path, required=True)
    p.add_argument('--instance', type=int, required=True)
    p.add_argument('--ssm-tools', type=Path, required=True)
    p.add_argument('--retry-preflight', action='store_true',
                   help='Retry an inspected original claim before any retirement intent, staging or job launch')
    p.add_argument('--retry-after-retirement', action='store_true',
                   help='Resume the original untouched E606 claim after the completed E599 retirement')
    p.add_argument('--resume-wait', action='store_true', help='Reuse an unclaimed waiter on its original lease and sequence')
    p.add_argument('--prepare', action='store_true',
                   help='Build and verify a new pinned continuation locally. Add --run to deploy it on the retained lease.')
    p.add_argument('--run', action='store_true')
    a = p.parse_args()
    launch(a.group, a.folder, a.after, a.receipt, a.instance, a.ssm_tools, run=a.run, resume_wait=a.resume_wait,
           retry_preflight=a.retry_preflight, retry_after_retirement=a.retry_after_retirement, prepare=a.prepare)
