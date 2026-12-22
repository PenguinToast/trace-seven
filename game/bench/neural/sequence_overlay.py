"""Build the E1272 learner without importing Torch on the operator."""
import future_overlay


def render(name, source):
    raw = future_overlay.render(name, source)

    def edit(match, replacement):
        nonlocal raw
        if raw.count(match) != 1:
            raise ValueError('Changed order head hook in '+name)
        raw = raw.replace(match, replacement)

    if name == 'encoder_pack.py':
        edit(b'scores = net.policy(readout)',
             b'features = net.policy[2](net.policy[1](net.policy[0](readout)))\n    scores = net.policy[3](features)')
        edit(b'net.effects(choice).float(), choice',
             b'net.effects(choice).float(), centered(features, selected, logits, legal)')
        raw += b'\nfrom click_overlay import centered\n'
    elif name == 'native.py':
        edit(b'from future_objective import Forecast', b'from click_overlay import OrderForecast as Forecast')
        edit(b'import future_menu', b'import click_stage as future_menu')
    compile(raw, name, 'exec')
    return raw
