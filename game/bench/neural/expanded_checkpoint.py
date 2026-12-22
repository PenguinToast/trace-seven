"""E1243. Retain the audited, expanded Scratch fork without touching the Rust learner."""
from copy import deepcopy
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
import re
from tempfile import NamedTemporaryFile

import torch

import catalog_transfer as transfer
from checkpoint_window import regular, require
from native_resume import _names, _optimizer


PARENT = '6a8a422b2d82203ceb61f265065c885bc0705d8767e543c91fc02c83e729c289'
PANEL = Path('.neural/grow-field-e1201/weights')


def _pin(value):
    return isinstance(value, str) and re.fullmatch('[0-9a-f]{64}', value) is not None


def _json(value):
    return json.dumps(value, sort_keys=True, allow_nan=False, separators=(',', ':'))


def _template(net, opt):
    # Prints are a non-persistent buffer. A checkpoint alone cannot reconstruct
    # them with model.load, which only knows the original 613 designs.
    return dict(version=1, study='E1243', parent=PARENT, teacher_free=True,
                schema=net.spec, config=net.config, catalog_hash=net.catalog_hash,
                names=_names(net, opt), groups=opt.state_dict()['param_groups'],
                shapes={k: [list(v.shape), str(v.dtype)] for k, v in net.state_dict().items()})


def _attach(net, opt):
    step = int(opt.state[net.design.weight]['step'])
    net._expanded_base = (_json(_template(net, opt)), step)
    net._expanded_next = (0, step, None)


def load(cmd):
    """Start with the original Grow A0 optimizer, including its learning rate."""
    doc, parent, net, opt = transfer._bind(transfer.load, PANEL=PANEL, PARENT=PARENT)(cmd)
    require(len(net.spec['cardIds']) == 2653 and net.spec['extended_catalog'] == transfer.EXTENSION
            and net.device.type == 'cpu', 'Wrong expanded policy')
    _attach(net, opt)
    return doc, parent, net, opt


def _receipt(record, base_step):
    require(isinstance(record, dict) and record == json.loads(_json(record)) and
            type(record.get('seed')) is int and type(record.get('round')) is int and record['round'] >= 0
            and record.get('parent') == PARENT and all(_pin(record.get(k)) for k in ('schedule', 'audit'))
            and 'previous' in record and isinstance(record.get('adam'), list) and len(record['adam']) == 2
            and all(type(v) is int for v in record['adam']), 'Invalid training receipt')
    before, after = record['adam']
    require(after > before and (before == base_step and record['previous'] is None if record['round'] == 0
                                else before > base_step and _pin(record['previous'])), 'Invalid checkpoint ancestry')
    return _json(record)


def _same(a, b):
    if type(a) is not type(b):
        return False
    if isinstance(a, torch.Tensor):
        return a.dtype == b.dtype and a.device == b.device and torch.equal(a, b)
    if isinstance(a, dict):
        return a.keys() == b.keys() and all(_same(v, b[k]) for k, v in a.items())
    if isinstance(a, (list, tuple)):
        return len(a) == len(b) and all(_same(x, y) for x, y in zip(a, b))
    return a == b


def _checked(raw, pin, net, opt):
    require(_pin(pin) and sha256(raw).hexdigest() == pin, 'Changed checkpoint bytes')
    state = torch.load(BytesIO(raw), map_location='cpu', weights_only=True)
    template, initial = net._expanded_base
    require(set(state) == {'template', 'receipt', 'model', 'optimizer', 'step'}
            and state['template'] == template == _json(_template(net, opt))
            and net.catalog_hash == sha256(net.prints.numpy().tobytes()).hexdigest(),
            'Changed policy, printed features or optimizer')
    receipt = json.loads(state['receipt'])
    require(_receipt(receipt, initial) == state['receipt'] and type(state['step']) is int
            and state['step'] == receipt['adam'][1], 'Changed training receipt')
    params = net.state_dict()
    require(params.keys() == state['model'].keys(), 'Missing or unexpected weights')
    for name, value in state['model'].items():
        require(isinstance(value, torch.Tensor) and value.shape == params[name].shape
                and value.dtype == params[name].dtype and torch.isfinite(value).all(), 'Invalid weight '+name)
    saved = state['optimizer']
    require(_same(saved['param_groups'], opt.state_dict()['param_groups']) and
            all(s['step'].item() == state['step'] and (s['exp_avg_sq'] >= 0).all()
                for s in saved['state'].values()), 'Inconsistent AdamW state')
    # The shared checker validates every moment and parameter association.
    # Stage its load separately so bad files never partially replace the caller.
    clone = deepcopy(opt, {id(p): p for p in net.parameters()})
    _optimizer(state, net, clone, _names(net, opt), True)
    require(_same(saved, clone.state_dict()), 'Changed AdamW readback')
    return state, receipt


def _advance(net, pin, receipt):
    net._expanded_next = (receipt['round']+1, receipt['adam'][1], pin)


def publish(folder, net, opt, receipt):
    """Publish one fully checked generation. Never truncate or replace an earlier child."""
    folder = Path(folder).absolute()
    require(folder.is_dir() and folder.resolve(strict=True) == folder, 'Unsafe checkpoint folder')
    path = folder/'child.pt'
    require(not os.path.lexists(path), 'Existing checkpoint')
    template, initial = net._expanded_base
    record = _receipt(receipt, initial)
    require((receipt['round'], receipt['adam'][0], receipt['previous']) == net._expanded_next,
            'Broken checkpoint chain')
    data = dict(template=template, receipt=record, model=net.state_dict(),
                optimizer=opt.state_dict(), step=receipt['adam'][1])
    staged = NamedTemporaryFile(dir=folder, delete=False, suffix='.partial')
    tmp = Path(staged.name)
    try:
        with staged as f:
            torch.save(data, f)
            f.flush()
            os.fsync(f.fileno())
        raw = regular(tmp).read_bytes()
        pin = sha256(raw).hexdigest()
        loaded, returned = _checked(raw, pin, net, opt)
        require(_same(loaded, data) and _same(returned, receipt), 'Incomplete checkpoint readback')
        # Windows rename fails on an existing destination. POSIX rename
        # would overwrite, so atomically link the verified file there.
        if os.name == 'nt':
            os.rename(tmp, path)
        else:
            os.link(tmp, path)
        require(regular(path).read_bytes() == raw, 'Changed published file')
    finally:
        tmp.unlink(missing_ok=True)
    _advance(net, pin, receipt)
    return pin


def restore(folder, pin, net, opt):
    """Restore a pinned generation into a freshly expanded Grow A0 template."""
    state, receipt = _checked(regular(Path(folder)/'child.pt').read_bytes(), pin, net, opt)
    net.load_state_dict(state['model'], strict=True)
    opt.load_state_dict(state['optimizer'])
    require(_same(state['model'], net.state_dict()) and _same(state['optimizer'], opt.state_dict()),
            'Incomplete state restore')
    _advance(net, pin, receipt)
    return receipt
