"""E1259. Arrange audited 16-row blocks into contiguous Runner windows.

Only used inside the paired post-verification learner. Each group of four
blocks is one GPU column for 64 steps. A new sequence or a 64-row boundary
loads its own recorded memory. Corp always starts every block separately.
"""
from hashlib import sha256
from unittest.mock import patch

from stock_gate import require


def pack(bundles,rng):
    """Pack 4, 3+1, 2+2, 2+1+1 and singletons. No split or duplicated blocks."""
    by_size = [[] for _ in range(5)]
    for group in bundles:
        require(1<=len(group)<=4,'Invalid history span')
        by_size[len(group)].append(group)
    _,singles,pairs,triples,fours = by_size
    require(len(singles)>=len(triples),'Insufficient Corp blocks')
    rng.shuffle(singles)
    rng.shuffle(pairs)
    groups = list(fours)
    groups.extend(group+singles.pop() for group in triples)
    while len(pairs)>1:
        groups.append(pairs.pop()+pairs.pop())
    tail = pairs.pop() if pairs else ()
    for item in singles:
        tail += item
        if len(tail)==4:
            groups.append(tail)
            tail = ()
    rng.shuffle(groups)
    if tail:
        groups.append(tail)
    return groups


class Layout:
    def __init__(self,cache,sequences,enabled):
        import numpy as np
        import torch
        self.cache,self.sequences,self.enabled = cache,sequences,enabled
        require(cache.sequences is sequences and len(sequences)%2==0
                and cache.length==16 and len(cache.index)>0,'Wrong cache')
        self.blocks = [None]*len(cache.index)
        self.widths = np.array([[row[0],row[1]] for row in cache.shapes])
        self.weave = []
        self.owners = []
        self.next_block = np.zeros(len(cache.index),np.bool_)
        self.round = 0
        pop = sha256()
        for j,seq in enumerate(sequences):
            rows = seq.rows
            n = len(rows)
            side = j%2
            require(n and all(r[4]==side for r in rows),'Mixed seat sequence')
            turns = np.fromiter((int(row[6]) for row in rows),np.int32,n)
            require(turns[0]>=0 and (turns[1:]>=turns[:-1]).all(),'Invalid seat clock')
            pop.update(np.array([j,n],dtype='<i4').tobytes())
            pop.update(turns.astype('<i4',copy=False).tobytes())
            span = 64 if side else 16
            for start in range(0,n,span):
                offsets = range(start,min(start+span,n),16)
                ids = tuple(cache.index[id(seq),s] for s in offsets)
                for b,s in zip(ids,offsets,strict=True):
                    require(b==len(self.owners) and self.blocks[b] is None and
                            cache.shapes[b][3]==min(16,n-s),'Incorrect packed block ID')
                    self.owners.append(side)
                    self.blocks[b] = (seq,s)
                    self.next_block[b] = s!=start
                self.weave.append(ids)
                if side:
                    clock = turns[start:start+span]
                    self.round += int(np.count_nonzero(clock[1:]!=clock[:-1]))
        require(len(self.owners)==len(self.blocks) and self.widths.shape==(len(self.blocks),2),
                'Omitted history')
        self.join = torch.from_numpy(self.next_block).to(cache.device)
        self.runner = sum(self.owners)
        self.corp = len(self.blocks)-self.runner
        self.short = int(self.next_block.sum())
        self.population = pop.hexdigest()
        self.lookup = None

    def order(self,sequences,length,batch_size,rng,bucket=False):
        import numpy as np
        require(sequences is self.sequences and bucket is True and length==16 and batch_size==1024
                and self.lookup is None,'Unexpected batch configuration')
        groups = pack(self.weave,rng)
        # Within a shuffled window bucket by widest legal menu and board.
        # Carry a possible final partial quartet last, as in the original PPO.
        full = len(self.blocks)//64
        widths = self.widths[np.array(groups[:full*16],dtype=int).reshape(-1,4)].max(1)
        bands = [((a+7)//8,b) for b,a in widths]
        order = []
        for start in range(0,full*16,256):
            indices = sorted(range(start,min(full*16,start+256)),key=bands.__getitem__)
            chunks = [indices[i:i+16] for i in range(0,len(indices),16)]
            rng.shuffle(chunks)
            order.extend(k for chunk in chunks for k in chunk)
        order.extend(range(full*16,len(groups)))
        ids = [i for k in order for i in groups[k]]
        require(len(ids)==len(self.blocks) and sorted(ids)==list(range(len(ids)))
                and all(not self.next_block[b] or (j%4 and ids[j-1]==b-1) for j,b in enumerate(ids)),
                'Dropped, split or repeated history')
        self.lookup = ids
        return [[self.blocks[i] for i in ids[j:j+64]] for j in range(0,len(ids),64)]

    def stats(self,calls):
        import numpy as np
        batches = (len(self.blocks)+63)//64
        require(self.lookup is not None and calls==batches,'Missing learner batch')
        result = dict(order=sha256(np.array(self.lookup,dtype='<i4').tobytes()).hexdigest(),
                      bundles=len(self.weave),runner=self.runner,corp=self.corp,short=self.short,
                      round=self.round,joins=self.short,cuts=self.round if self.enabled else self.short,
                      batches=batches,calls=calls)
        self.lookup = None
        return result


def recurrent(gru,x,h,stops,join):
    """Linked forward memory with only the incoming gradient masked at cuts.

    Both arms run the same float32 GRU cells. Join and clock are live device
    data. Padding to a quartet here never enters the policy or loss.
    """
    import torch
    g,t,w = x.shape
    require(t==16 and h.shape==(1,g,w) and stops.shape==(g,16) and join.shape==(g,)
            and gru.num_layers==1 and not gru.bidirectional and gru.batch_first
            and gru.input_size==gru.hidden_size==w,'Wrong recurrent layout')

    def quartet(a):
        if g%4:
            a = torch.cat((a,a.new_zeros((4-g%4,*a.shape[1:]))))
        return a.reshape(-1,4,*a.shape[1:])

    with torch.autocast(device_type=x.device.type,enabled=False):
        inputs = quartet(x.float()).flatten(1,2)
        initial = quartet(h[0].float())
        link = quartet(join)
        cuts = quartet(stops).flatten(1,2)
        # Each Corp block and the first block of every Runner bundle restart.
        # Within a block, only Runner rows can receive a round mask.
        weights = (gru.weight_ih_l0,gru.weight_hh_l0,gru.bias_ih_l0,gru.bias_hh_l0)
        output = []
        carry = initial[:,0]
        for step in range(64):
            if step%16==0 and step:
                carry = torch.where(link[:,step//16,None],carry,initial[:,step//16])
            stop = cuts[:,step,None]
            carry = torch.where(stop,carry.detach(),carry)
            carry = torch._VF.gru_cell(inputs[:,step],carry,*weights)
            output.append(carry)
        y = torch.stack(output,1).reshape(-1,16,w)[:g]
        return y,y[:,-1].unsqueeze(0)


def masks(state,join,enabled):
    """Reset at public round changes for Runner or at 16-row cuts for Short."""
    import torch
    g = len(join)
    turns = state[:,2].view(g,16)
    runner = (state[:,0]==1).view(g,16)
    prev = torch.roll(turns.flatten(),1).view(g,16)
    # At an unlinked start, the incoming state is constant behavior memory.
    # Explicitly clear the mask there to avoid even a redundant cross-seat test.
    first = (torch.arange(16,device=join.device)==0)[None,:]
    inside = ~first | join[:,None]
    short = first & join[:,None]
    return (turns!=prev) & runner & inside if enabled else short


class Passes:
    """Bind both optimized PPO passes to the same verified block inventory."""
    def __init__(self,ordered,layout,proof):
        self.ordered,self.layout,self.proof = ordered,layout,proof
        self.captured = set()

    def run(self,epoch,net,opt,sequences,args,rng,*,rl,resident,**options):
        import encoder_graph
        import learning
        layout = self.layout
        plan = self.ordered.plan
        require(rl is True and epoch is learning.epoch and sequences is layout.sequences
                and resident is layout.cache is plan.layout.cache and len(self.proof['passes'])<2,
                'Stitch requires the audited cache')
        original = encoder_graph.Batch.forward
        update = plan.update
        calls = routed = 0

        def forward(batch,model,state,board,actions,hidden,*rest,**kw):
            require(batch.layout is plan.layout and model is net,'Wrong encoder graph')
            join = layout.join.index_select(0,batch.ids)
            cut = masks(state,join,layout.enabled)
            def history(x,h):
                nonlocal routed
                routed += 1
                return recurrent(model.history,x,h,cut,join)
            with patch.object(model.history,'forward',history):
                return original(batch,model,state,board,actions,hidden,*rest,**kw)

        def submit(model,optimizer,blocks,*rest,**kwargs):
            nonlocal calls
            require(model is net and optimizer is opt and layout.lookup is not None
                    and [resident.index[id(s),start] for s,start in blocks]
                    ==layout.lookup[64*calls:64*(calls+1)],'Wrong submitted block order')
            before = routed
            old_hits = plan.hits
            result = update(model,optimizer,blocks,*rest,**kwargs)
            if plan.capture and plan.hits>old_hits:
                require(plan.graphs and all(id(graph) in self.captured or routed>before
                                            for graph in plan.graphs.values()),'Unbound training graph')
                self.captured.update(id(g) for g in plan.graphs.values())
            else:
                require(routed==before+1,'Missing recurrent call')
            calls += 1
            return result

        with (patch.object(learning,'batches',layout.order),patch.object(encoder_graph.Batch,'forward',forward),
              patch.object(plan,'update',submit)):
            result = self.ordered.run(epoch,net,opt,sequences,args,rng,rl=rl,resident=resident,**options)
        self.proof['passes'].append(layout.stats(calls))
        return result

    def finish(self):
        require(len(self.proof['passes'])==2,'Missing Stitch pass')
        return self.ordered.finish()
