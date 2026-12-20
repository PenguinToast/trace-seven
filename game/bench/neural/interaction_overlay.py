"""Seal the diagonal readout into E763's actor and shared PPO learner."""
from pathlib import Path

from dual_report import digest, require
import shared_retry_plan as original


HERE = Path(__file__).resolve().parent
ADAM = 'c202449a9dc8857a1112f33934be5195676df1fbef9df8bad7b7282442b656e4'


def _excerpt(name, start, end, expected):
    text = (HERE/name).read_text(encoding='utf-8')
    require(text.count(start) == 1, 'Ambiguous interaction source '+name)
    pos = text.index(start)
    body = text[pos:text.index(end, pos+len(start))]
    require(digest(body.encode()) == expected, 'Changed interaction source '+name)
    return body


def _edit(text, before, after):
    require(text.count(before) == 1, 'Changed E763 insertion point '+before)
    return text.replace(before, after)


CHECKPOINT = """    warm = metadata.get('warm_rate')
    if 'interaction_gain' in config or (isinstance(warm, dict) and 'diagonal' in warm):
        expected = dict(width=192, depth=3, mechanics=True)
        if isinstance(warm, dict) and warm.get('diagonal') is True:
            expected['interaction_gain'] = 1.0
        if (not isinstance(warm, dict) or type(warm.get('diagonal')) is not bool
                or warm.get('shared') is not True or metadata.get('teacher_free') is not True
                or spec.get('profile') != 'manual-compact-9-pass' or spec.get('version') != 2
                or config != expected or type(config.get('interaction_gain', 0.0)) is not float):
            raise ValueError('Inconsistent interaction checkpoint')
"""


def _model(text):
    head = _excerpt('model.py', 'class ActionContext(nn.Module):', 'class Policy(nn.Module):',
                    '8515f9a4e2e4bb6b9b010d8f150fad7ab3e1edc8921a11e027bf6e229f664c59')
    setup = _excerpt('model.py', '        self.interaction = None\n', '    def enable_seat_projection(self):',
                     '42985af83b758b19034a07ab82f96c092a268c248f444becb40bc8c4a187072f')
    delta = _excerpt('model.py', '        if self.interaction is not None:\n            logits',
                     '        if self.routes is not None:\n',
                     '1f7bab76dc34b33dfdecd4bb7598cf8f32a7fcff00589275294ed21d101717a8')
    text = _edit(text, 'class Policy(nn.Module):', head+'class Policy(nn.Module):')
    text = _edit(text, 'relation_attention=None):', 'relation_attention=None, interaction_gain=None):')
    anchor = '            self.enable_relation_attention(relation_attention)\n\n'
    text = _edit(text, anchor, anchor[:-1]+setup)
    route = '        if self.routes is not None:\n            logits'
    text = _edit(text, route, delta+route)
    check = 'def _check_relation(spec, config, metadata):\n'
    return _edit(text, check, check+CHECKPOINT)


def _encoder(text):
    delta = _excerpt('encoder_pack.py', '    if net.interaction is not None:\n', '    value = net.value(',
                     '5a93f9b1c020eb40076e87fd18628e6f195ac1a5018158e36e41aeeaf1238260')
    text = _edit(text, 'net.config == dict(width=192, depth=3, mechanics=True)', 'net.grouped_architecture()')
    return _edit(text, '    value = net.value(', delta+'    value = net.value(')


RECEIPT = """def interaction(model, record):
    active = model.interaction is not None
    gain = model.interaction.gain if active else 0.0
    require(record['shared'] is True and record['diagonal'] is active and model.grouped_architecture()
            and type(gain) is float and gain == (1.0 if active else 0.0),
            'Wrong interaction architecture or arm')
    return dict(enabled=active, gain=gain)


"""


def _warm(text):
    text = _edit(text, 'from shared_rule import', 'from interaction_rule import')
    restore = 'def restore(model, opt, state, args, record):'
    text = _edit(text, restore, RECEIPT+restore)
    # On restart the queue already loaded the saved model. Validate the
    # parameter map and optimizer before its first resumed shuffle and step.
    restart = "               'Wrong shared restart')\n"
    text = _edit(text, restart, restart+"""        interaction(model, record)
        names = _names(model, opt)
        require(opt.state_dict()['param_groups'] == state['optimizer']['param_groups']
                and names == [list(dict(model.named_parameters()))]
                and [k for k in state['model'] if k in names[0]] == names[0], 'Wrong resumed parameter order')
        _optimizer(state, model, opt, names, True)
""")
    # The parent is always the original E475 model. Preserve its complete
    # optimizer verification before adding a single trailing parameter.
    start = '\n    _optimizer(state, model, opt, names, True)\n'
    return _edit(text, start, start+"""    if record['diagonal'] is True:
        from interaction_adam import append_interaction
        append_interaction(model, opt, 1.0)
    interaction(model, record)
""")


def _native(text):
    mark = '        sequences, masks, digest, behavior, decisions, clock_info = prepared\n'
    return _edit(text, mark, mark+"        clock_info['interaction'] = warm_rate.interaction(model, warm)\n")


def changed_scripts(src):
    """Return just the replacements and new AdamW helper for a verified E763 member tree."""
    helper = (HERE/'interaction_adam.py').read_bytes().replace(b'\r\n', b'\n')
    require(digest(helper) == ADAM, 'Changed interaction AdamW helper')
    scripts = {'interaction_adam.py': helper}
    for name, transform in (('model.py', _model), ('encoder_pack.py', _encoder),
                            ('warm_rate.py', _warm), ('native.py', _native)):
        raw = (src/name).read_bytes()
        require(digest(raw) == original.SCRIPTS[name], 'Changed E763 learner '+name)
        scripts[name] = transform(raw.decode()).encode()
    for name, data in scripts.items():
        compile(data, name, 'exec')
    return scripts
