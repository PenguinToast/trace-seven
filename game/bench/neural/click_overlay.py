"""E1272. Isolate order supervision from the E899 menu-availability probe.

Use the sampled move's pre-logit representation relative to its legal
alternatives at the opening. Keep the policy probabilities fixed in
this auxiliary path. No future observation is supplied to the actor.
"""
import torch

import click_stage
import future_objective
import future_overlay


class OrderForecast(future_objective.Forecast):
    def loss(self, features, batch):
        return self.objective(features, *click_stage.gather(batch))

    def snapshot(self, iteration):
        return dict(super().snapshot(iteration), target='E1272/order')

    def restore(self, saved):
        if saved.get('target') != 'E1272/order':
            raise ValueError('Expected an order checkpoint')
        super().restore({k: v for k, v in saved.items() if k != 'target'})


def centered(features, selected, logits, legal):
    # A padded row can have no legal actions. Zero its weights after
    # normalizing. No gradients through the policy used to form the mean.
    with torch.autocast(device_type=logits.device.type, enabled=False):
        fixed = logits.detach().float().masked_fill(~legal, -torch.inf)
        p = fixed.softmax(-1).masked_fill(~legal, 0.)
        mean = torch.bmm(p[:, None], features.float()).squeeze(1)
        return features[torch.arange(len(selected), device=selected.device), selected].float()-mean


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
