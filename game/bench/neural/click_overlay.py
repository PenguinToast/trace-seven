"""E1272. Isolate order supervision from the E899 menu-availability probe.

Use the sampled move's pre-logit representation relative to its legal
alternatives at the opening. Keep the policy probabilities fixed in
this auxiliary path. No future observation is supplied to the actor.
"""
import torch

import click_stage
import future_objective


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
