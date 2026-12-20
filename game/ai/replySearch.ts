// Choices lead to PUBLIC observations. A reply may depend on the
// observation. If a choice can't handle one defense, there's no need
// to generate its remaining observations. The generator should try
// likely refutations first. Hidden possibilities that produce the
// same observation must stay together in one successor.
export type ReplyMove<S, A> = {
  move: A
  priority?: number
} & (
  { value: number } |
  { observations: () => Generator<S | undefined> }
)

export type Proof<A> = {
  move: A
  value: number
  /** Responses in observation order. Empty for a terminal valuation. */
  replies: Proof<A>[]
}

type Task = { priority: number; run: () => void }

function enqueue(heap: Task[], task: Task) {
  let i = heap.length
  heap.push(task)
  while (i) {
    const parent = (i - 1) >> 1
    if (heap[parent].priority >= task.priority) break
    heap[i] = heap[parent]
    i = parent
  }
  heap[i] = task
}

function next(heap: Task[]) {
  const root = heap[0], last = heap.pop()!
  if (heap.length) {
    let i = 0
    for (;;) {
      let child = 2 * i + 1
      if (child >= heap.length) break
      if (child + 1 < heap.length && heap[child + 1].priority > heap[child].priority) child++
      if (last.priority >= heap[child].priority) break
      heap[i] = heap[child]
      i = child
    }
    heap[i] = last
  }
  return root
}

/** Best-first, bounded AND/OR search. Priority only allocates work.
 * The value backed up is always a fully explored policy's floor.
 * An unpriced effect (undefined), a cycle or the work cap cannot
 * become a free pass. Only reachable terminals can start a backup. */
export function replySearch<S, A>(start: S, spec: {
  key: (state: S) => string | undefined
  moves: (state: S) => Iterable<ReplyMove<S, A>>
  priority: (state: S) => number
  limit: number
  sufficient?: (proof: Proof<A>) => boolean
}) {
  type Node = { proof?: Proof<A>; dependents: (() => void)[] }
  const nodes = new Map<string, Node>()
  const tasks: Task[] = []
  let expanded = 0

  function expand(state: S): Node {
    const key = spec.key(state)
    const seen = key !== undefined && nodes.get(key)
    if (seen) return seen
    const node: Node = { dependents: [] }
    if (key !== undefined) nodes.set(key, node)
    expanded++
    function improve(move: A, value: number, children: Node[]) {
      if (!(value > (node.proof?.value ?? -Infinity))) return
      // Immutable snapshots let a parent keep its cheapest complete
      // policy while the search is still improving another response.
      node.proof = { move, value, replies: children.map(t => t.proof!) }
      for (const notify of node.dependents) notify()
    }
    const priority = spec.priority(state)
    for (const edge of spec.moves(state)) {
      if ('value' in edge) {
        improve(edge.move, edge.value, [])
        continue
      }
      let outcomes: Generator<S | undefined> | undefined
      const children: Node[] = []
      let complete = false
      function backup() {
        if (!complete) return
        let floor = Infinity
        for (const child of children) floor = Math.min(floor, child.proof!.value)
        // Prefer the shorter of otherwise equivalent paths.
        improve(edge.move, floor - 0.01, children)
      }
      const generate = edge.observations
      function admit() {
        outcomes ??= generate()
        const o = outcomes.next()
        if (o.done) {
          complete = children.length > 0
          backup()
        } else if (o.value !== undefined) {
          const child = expand(o.value)
          children.push(child)
          let answered = false
          const solved = () => {
            if (answered) backup()
            else {
              answered = true
              enqueue(tasks, { priority: Infinity, run: admit })
            }
          }
          child.dependents.push(solved)
          if (child.proof) solved()
        }
      }
      enqueue(tasks, { priority: priority + (edge.priority ?? 0), run: admit })
    }
    return node
  }

  const root = expand(start)
  let pops = 0
  while (tasks.length && pops < spec.limit) {
    next(tasks).run()
    pops++
    if (root.proof && spec.sufficient?.(root.proof)) break
  }
  return { best: root.proof, expanded, pops }
}
