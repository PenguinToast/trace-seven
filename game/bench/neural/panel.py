"""Run all four matched opponents from one locked configuration."""
import argparse
from contextlib import redirect_stdout
import hashlib
import json
from pathlib import Path
import secrets
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from collect import positive
from scorecard import FINAL, ROTATION, evaluate, read_rows, validate_links


def digest(file):
    return hashlib.sha256(file.read_bytes()).hexdigest()


def pilot_profiles(args):
    """Check both checkpoints before creating output or spending a confirmation deal."""
    from model import COMPACT_PROFILES, checkpoint_profile, checkpoint_version
    compact = getattr(args, 'compact', False)
    if compact and (args.confirm or not args.manual or args.selective or args.search
                    or args.routes or (args.generator and not args.refine_worlds)):
        raise ValueError('--compact needs --manual on development deals without selective play or tactical search')
    profile = checkpoint_profile(args.checkpoint)
    if compact and args.refine_worlds and profile != 'manual-compact-9-pass':
        raise ValueError('Compact refinement requires 9-pass')
    if checkpoint_profile(args.past) is not None:
        raise ValueError('Use a full checkpoint as Past')
    if profile is None and not compact:
        return None
    if not compact or profile not in COMPACT_PROFILES:
        raise ValueError('Specify --compact only with a supported compact challenger')
    if checkpoint_version(args.past) != 2:
        raise ValueError('Compact evaluation requires full v2 Past')
    return {'net': profile}


def _opponent(cmd, log_path, workers):
    from train import arguments, main
    with log_path.open('x', encoding='utf8') as log, redirect_stdout(log):
        main(arguments(cmd), eval_pool=workers)


def _past_worker(cmd, log_path):
    """A fresh persistent simulator pool, created only in the spawned process."""
    from workers import WorkerPool
    with WorkerPool() as workers:
        _opponent(cmd, log_path, workers)


def run(args):
    from workers import WorkerPool
    confirm = args.confirm
    overlap = getattr(args, 'overlap_past', False)
    if overlap and (confirm or not args.deterministic or args.search or args.refine_worlds or args.ensemble):
        raise ValueError('--overlap-past requires deterministic development play without search or ensembles')
    games = args.games or (ROTATION if confirm else 144)
    audit = getattr(args, 'run_audit', False)
    if audit and (confirm or args.search or args.refine_worlds):
        raise ValueError('Run audits require a development panel without planning')
    if confirm and (games % ROTATION or args.deals):
        raise ValueError('Confirmation needs complete rotations and generates a fresh prefix')
    if args.routes and not args.search:
        raise ValueError('Specify --search for route planning')
    if args.generator and not args.refine_worlds:
        raise ValueError('Specify --refine-worlds for a learned sampler')
    if args.refine_worlds and (confirm or args.binary or args.search or args.refine_worlds > args.proposals):
        raise ValueError('Use compatible development settings for frozen-policy search')
    profiles = pilot_profiles(args)
    facts = getattr(args, 'pass_facts', False)
    if facts and profiles != {'net': 'manual-compact-8-pass'}:
        raise ValueError('--pass-facts requires the compact 8-pass challenger')
    destinations = getattr(args, 'runner_destinations', False)
    links = getattr(args, 'current_links', False)
    if destinations or links:
        validate_links(profiles, vars(args))
    checkpoint = digest(args.checkpoint)
    frozen = digest(args.past)
    if checkpoint == frozen:
        raise ValueError('Pick a separate frozen neural opponent')
    identity = dict(checkpoint=checkpoint)
    if getattr(args, 'ensemble', None):
        from controls import ensemble_identity
        if confirm or args.compact or args.search or args.refine_worlds or not args.sample:
            raise ValueError('Ensembles require sampled full development panels without planning')
        method, partner = args.ensemble
        identity = ensemble_identity(method, checkpoint, digest(Path(partner)), frozen)
    folder = args.directory
    folder.mkdir(parents=True, exist_ok=False)
    pool = 'confirm' if confirm else 'dev'
    deals = args.deals or pool + '-' + secrets.token_hex(16)
    common = ['--pool', pool, '--checkpoint', str(args.checkpoint), '--games', str(games), '--deals', deals,
              '--workers', str(args.workers), '--parallel', str(args.parallel), '--baseline', 'hard',
              '--runtime', args.runtime, '--groups', str(args.groups)]
    common += ['--control-cache', str(args.control_cache or folder.parent / 'controls')]
    common += ['--temperature', str(args.temperature)]
    if audit:
        common.append('--run-audit')
    # Manual windows can multiply the number of legal decisions per turn.
    # Match the native policy horizon across the whole development panel.
    if args.manual and not confirm:
        common += ['--max-steps', '6000']
    if args.search:
        common += ['--search', str(args.search)]
    if args.refine_worlds:
        common += ['--refine-worlds', str(args.refine_worlds), '--proposals', str(args.proposals),
                   '--refine-limit', str(args.refine_limit)]
        if args.generator:
            common += ['--generator', str(args.generator)]
    for flag in ('routes', 'sample', 'manual', 'selective', 'binary', 'profile', 'headless', 'deterministic'):
        if getattr(args, flag):
            common.append('--' + flag)
    if getattr(args, 'ensemble', None):
        common += ['--ensemble', *args.ensemble]
    plan = dict(opponents=FINAL, common=common, past=frozen, **identity)
    if profiles:
        common.append('--compact')
        plan['profiles'] = profiles
    if facts:
        common.append('--pass-facts')
    if destinations:
        common.append('--runner-destinations')
    if links:
        common.append('--current-links')
    (folder / 'plan.json').write_text(json.dumps(plan, indent=2), encoding='utf8')
    order = ('guarded', 'past', 'medium', 'hard')
    files = [folder / (opponent + '.jsonl') for opponent in order]
    commands = {}
    for opponent, path in zip(order, files):
        cmd = ['eval', *common, '--opponent', opponent, '--results', str(path)]
        if opponent == 'past':
            cmd += ['--past', str(args.past)]
        commands[opponent] = cmd, path.with_suffix('.log')

    # Never mix batches or split a population. The separate interpreter
    # isolates the RNG, CUDA context, simulator processes and log redirection.
    # Keep the original report order and finish all transfer games before Hard.
    with WorkerPool() as workers:
        def play(opponent):
            _opponent(*commands[opponent], workers)
            print(f'Finished {opponent}', flush=True)

        if overlap:
            from concurrent.futures import ProcessPoolExecutor
            from multiprocessing import get_context
            with ProcessPoolExecutor(max_workers=1, mp_context=get_context('spawn')) as executor:
                past = executor.submit(_past_worker, *commands['past'])
                play('guarded')
                play('medium')
                past.result()
            print('Finished past', flush=True)
        else:
            for opponent in order[:-1]:
                play(opponent)
        play('hard')
    report = evaluate(read_rows(files), games=games, final=confirm, details=True)
    if (report['settings']['checkpoint'] != identity['checkpoint'] or report['settings']['past'] != frozen
            or report['settings'].get('pass_facts', False) != facts
            or report['settings'].get('runner_destinations', False) != destinations
            or report['settings'].get('current_links', False) != links
            or report['settings'].get('profiles') != profiles or report['settings'].get('run_audit', False) != audit):
        raise ValueError('A pilot changed relative to the original plan')
    (folder / 'report.json').write_text(json.dumps(report, indent=2, allow_nan=False), encoding='utf8')
    if 'capped_nonwins' in report:
        print('Development challenger reached the step cap', json.dumps(report['capped_nonwins']))
    for side, seat in report['seats'].items():
        for opponent, pair in {**seat['by_opponent'], 'transfer': seat['transfer']}.items():
            print(side, opponent, json.dumps(pair, allow_nan=False))
    print(report['verdict'])
    return int(report['verdict'] == 'fail')


def arguments(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path)
    parser.add_argument('--checkpoint', type=Path, required=True)
    parser.add_argument('--ensemble', nargs=2, metavar=('METHOD', 'CHECKPOINT'),
                        help='Combine the candidate with a second frozen policy by logits or probabilities')
    parser.add_argument('--past', type=Path, required=True)
    parser.add_argument('--games', type=positive)
    parser.add_argument('--parallel', type=positive, default=192)
    parser.add_argument('--workers', type=positive, default=6)
    parser.add_argument('--runtime', default='node')
    parser.add_argument('--groups', type=positive, default=1)
    parser.add_argument('--temperature', type=float, default=1.)
    parser.add_argument('--control-cache', type=Path)
    parser.add_argument('--overlap-past', action='store_true',
                        help='run Past concurrently with Guarded and Medium in deterministic development '
                             'panels, using a second process and the same worker count per opponent')
    parser.add_argument('--search', type=positive)
    parser.add_argument('--refine-worlds', type=positive)
    parser.add_argument('--refine-limit', type=positive, default=6)
    parser.add_argument('--proposals', type=positive, default=8)
    parser.add_argument('--generator', type=Path)
    parser.add_argument('--deals', help='repeat a prefix on the development field')
    parser.add_argument('--confirm', action='store_true', help='consume the independent confirmation field')
    parser.add_argument('--run-audit', action='store_true', help='retain Runner opportunities in dev game results')
    parser.add_argument('--pass-facts', action='store_true',
                        help='retain explicit observations while bypassing Continue on compact 8-pass')
    parser.add_argument('--runner-destinations', action='store_true',
                        help='evaluate visible Runner destinations on a compact 8 or 8-pass challenger')
    parser.add_argument('--current-links', action='store_true',
                        help='link current actions and focus for both compact 8 challenger seats, keeping compact history')
    parser.add_argument('--compact', action='store_true',
                        help='evaluate a compact challenger on manual development deals against full-v2 Past')
    for name in ('routes', 'sample', 'manual', 'selective', 'binary', 'profile', 'headless', 'deterministic'):
        parser.add_argument('--' + name, action='store_true')
    return parser.parse_args(argv)


if __name__ == '__main__':
    raise SystemExit(run(arguments()))
