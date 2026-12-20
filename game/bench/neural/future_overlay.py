"""E899. Isolated training-only delta against the pinned E859 PPO stack.

No changes to inference, the model state_dict, rewards, GAE or simulator.
Use only inside a new package with a sealed warm_rate.forecast_mode
assignment. The probe and shared variants execute the same two passes.
"""
from hashlib import sha256


ORIGINAL = {
    'encoder_pack.py': 'f13257cc6d4bfba423305e16b9a999842d7a25d8b25fcc2ef6ed5ffc3b581454',
    'learning.py': 'f6bb7ddffd6a66f0c6e556b50ce29022e8204d7fe9563b6a528725a0405f68aa',
    'ppo_graph.py': '45bfbc9f5048ad3bddf177fd925c4544ee3db602c168c734888a49be40c693b5',
    'native.py': 'e310e30ed00312bedadc3110fd779c4e5bbda9e8c0e7660d8bf1d418267c1b67',
}


def render(name, source):
    if sha256(source).hexdigest() != ORIGINAL[name]:
        raise ValueError('Wrong PPO baseline '+name)
    raw = source.decode().replace('\r\n', '\n')

    def edit(match, replacement):
        nonlocal raw
        if raw.count(match) != 1:
            raise ValueError('Missing unique PPO hook '+name)
        raw = raw.replace(match, replacement)

    if name == 'encoder_pack.py':
        edit('net.effects(choice).float()', 'net.effects(choice).float(), choice')
    elif name == 'learning.py':
        # Only the compact training readout has a sixth entry. The evaluator
        # still sees the original Policy.forward and no labels.
        edit('            loss.backward()', '''            forecast = resident.cache.forecast
            forecast_loss, forecast_stats = forecast.loss(output[5], resident)
            loss = loss + forecast_loss
            loss.backward()''')
        edit('torch.cat([totals.detach(), accuracy])', 'torch.cat([totals.detach(), accuracy, forecast_stats])')
        edit('metrics = torch.zeros(13,', 'metrics = torch.zeros(16,')
        edit('            norms.append(torch.nn.utils.clip_grad_norm_(net.parameters(), 1., error_if_nonfinite=False))',
             '''            main_norm = torch.nn.utils.clip_grad_norm_(net.parameters(), 1., error_if_nonfinite=False)
            head_norm = resident.cache.forecast.step()
            norms.append(torch.maximum(main_norm, head_norm))''')
        edit('roots, slots = metrics.tolist()', 'roots, slots, eligible, error, zero = metrics.tolist()')
        edit("    if sampler is not None:\n        result['block_sample']",
             """    result['forecast'] = dict(mode=resident.cache.forecast.mode, eligible=int(eligible),
                              squared_error=error, zero_error=zero, steps=resident.cache.forecast.steps)
    if sampler is not None:
        result['block_sample']""")
    elif name == 'ppo_graph.py':
        # Graph capture creates fresh gradient addresses. Restore the
        # matching head buffers on replay, including after dynamic tails.
        edit('self.params = list(model.parameters())',
             'self.params = list(model.parameters()) + list(data.cache.forecast.parameters())')
    elif name == 'native.py':
        # queue_native.load substitutes the last committed checkpoint at
        # initialize(). This paired worker never uses the CLI Boundary path.
        # warm_rate.restore has already admitted this exact parent or prefix.
        edit('    del parent_state', '''    from future_objective import Forecast
    import future_menu
    meta = parent_state["metadata"]
    restart = meta.get("warm_rate") == warm
    cursor = parent_state["step"] // args.epochs if restart else 0
    if (restart != ("forecast" in meta) or (restart and not 0 < cursor < args.iterations)):
        raise ValueError("Missing or unexpected forecast checkpoint")
    forecast = Forecast(model.width, warm_rate.forecast_mode(warm), device,
                        start=cursor, saved=meta.get("forecast"))
    if restart:
        # Match queue_catalogue.restore for the additional AdamW slots.
        # Restore the original key sharing lost in torch.load so resumed
        # checkpoints are byte-identical, including the pickled metadata.
        for p, slot in forecast.opt.state.items():
            forecast.opt.state[p] = {sys.intern(k): v for k, v in slot.items()}
    age = warm["parent"]["adam_steps"] + forecast.steps
    slots = parent_state["optimizer"]["state"]
    if not slots or any(s["step"].item() != age for s in slots.values()):
        raise ValueError("Forecast and policy optimizer ages disagree")
    del parent_state, meta, slots''')
        edit("        staged = phase_end()", """        labels = future_menu.stage(resident, results, smoke=args.device == 'cpu')
        resident.forecast = forecast
        forecast_start = forecast.steps
        staged = phase_end()""")
        edit('                print(json.dumps(dict(ppo=metrics)), flush=True)',
             """                if metrics['forecast']['eligible'] != labels['corp']['eligible'] + labels['runner']['eligible']:
                    raise ValueError('Missed future menus in PPO')
                print(json.dumps(dict(ppo=metrics)), flush=True)""")
        edit('        coverage, shared = ordered.finish()', """        coverage, shared = ordered.finish()
        if forecast.steps-forecast_start != sum(s['steps'] for s in shared['passes']):
            raise ValueError('Forecast optimizer and PPO step counts disagree')""")
        edit("            save(args.output / f'{i:04d}.pt',",
             """            extra['forecast'] = forecast.snapshot(i)
            save(args.output / f'{i:04d}.pt',""")
        edit('dict(warm_rate=warm, shared=shared,', 'dict(future_labels=labels, warm_rate=warm, shared=shared,')
    compile(raw, name, 'exec')
    return raw.encode()
