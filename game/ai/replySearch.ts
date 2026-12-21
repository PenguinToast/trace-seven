// Choices lead to PUBLIC observations. A reply may depend on the
// observation. If a choice can't handle one defense, there's no need
// to generate its remaining observations. The generator should try
// likely refutations first. Hidden possibilities that produce the
// same observation must stay together in one successor. Only chance
// outcomes (e.g. an observed draw) carry probabilities.
type Outcome<S> = { state: S | undefined; probability: number }
export const stepPenalty = 0.01
export type ReplyMove<S, A> = {
  move: A
  priority?: number
} & (
  { value: number } |
  { observations: () => Generator<S | undefined> } |
  { chance: () => Generator<Outcome<S>> }
)

export type Proof<A> = {
  move: A
  value: number
  /** Responses in observation order. Empty for a terminal valuation. */
  replies: Proof<A>[]
  /** Positive weights in reply order, only for a complete chance branch. */
  probabilities?: number[]
}

/** Minimum over adversarial replies, expectation over verified chance
 * outcomes. Divide by the sum to remove floating-point rounding error. */
export function replyValue<T>(replies: readonly T[], value: (t: T) => number, probabilities?: readonly number[]) {
  if (!probabilities) {
    let floor = Infinity
    for (const child of replies) floor = Math.min(floor, value(child))
    return floor
  }
  let total = 0, weighted = 0
  for (let i = 0; i < replies.length; i++) {
    const p = probabilities[i]
    total += p
    weighted += p * value(replies[i])
  }
  return weighted / total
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
 * Only complete policies back up a value through all required outcomes.
 * An unpriced effect (undefined), a cycle or the work cap cannot
 * become a free pass. Only reachable terminals can start a backup. */
export function replySearch<S, A>(start: S, spec: {
  key: (state: S) => string | undefined
  moves: (state: S) => Iterable<ReplyMove<S, A>>
  priority: (state: S) => number
  limit: number
  sufficient?: (proof: Proof<A>) => boolean
}) {
  type Node = { proof?: Proof<A>; dependents: { parent: Node; notify: () => void }[] }
  const nodes = new Map<string, Node>()
  const tasks: Task[] = []
  let expanded = 0

  // A reroll leading back to the same state could otherwise improve
  // its own expected value repeatedly outside the work queue.
  function cycle(parent: Node, child: Node) {
    const ancestors = new Set([parent])
    for (const node of ancestors) {
      if (node === child) return true
      for (const d of node.dependents) ancestors.add(d.parent)
    }
    return false
  }

  function expand(state: S, parent?: Node): Node | undefined {
    const key = spec.key(state)
    const seen = key !== undefined && nodes.get(key)
    if (seen) return parent && cycle(parent, seen) ? undefined : seen
    const node: Node = { dependents: [] }
    if (key !== undefined) nodes.set(key, node)
    expanded++
    function improve(move: A, value: number, children: Node[], probabilities?: number[]) {
      if (!(value > (node.proof?.value ?? -Infinity))) return
      // Immutable snapshots let a parent keep its cheapest complete
      // policy while the search is still improving another response.
      node.proof = { move, value, replies: children.map(t => t.proof!) }
      if (probabilities) node.proof.probabilities = probabilities
      for (const d of node.dependents) d.notify()
    }
    const priority = spec.priority(state)
    for (const edge of spec.moves(state)) {
      if ('value' in edge) {
        improve(edge.move, edge.value, [])
        continue
      }
      let observations: Generator<S | undefined> | undefined, outcomes: Generator<Outcome<S>> | undefined
      const probabilities: number[] | undefined = 'chance' in edge ? [] : undefined
      let mass = 0
      const children: Node[] = []
      let complete = false
      function backup() {
        if (!complete) return
        // Prefer the shorter of otherwise equivalent paths.
        const price = replyValue(children, c => c.proof!.value, probabilities)
        improve(edge.move, price - stepPenalty, children, probabilities)
      }
      function finish() {
        complete = children.length > 0 && (!probabilities || Math.abs(mass - 1) <= Number.EPSILON * children.length)
        backup()
      }
      const admit = () => {
        let reply: S | undefined
        if ('chance' in edge) {
          const o = (outcomes ??= edge.chance()).next()
          if (o.done) return finish()
          const { probability } = o.value
          if (!(probability >= 0 && probability <= 1)) return
          if (!probability) return enqueue(tasks, { priority: Infinity, run: admit })
          mass += probability
          probabilities!.push(probability)
          reply = o.value.state
        } else {
          const o = (observations ??= edge.observations()).next()
          if (o.done) return finish()
          reply = o.value
        }
        if (reply === undefined) return
        const child = expand(reply, node)
        if (!child) return
        children.push(child)
        let answered = false
        const solved = () => {
          if (answered) backup()
          else {
            answered = true
            enqueue(tasks, { priority: Infinity, run: admit })
          }
        }
        child.dependents.push({ parent: node, notify: solved })
        if (child.proof) solved()
      }
      enqueue(tasks, { priority: priority + (edge.priority ?? 0), run: admit })
    }
    return node
  }

  const root = expand(start)!
  let pops = 0
  while (tasks.length && pops < spec.limit) {
    next(tasks).run()
    pops++
    if (root.proof && spec.sufficient?.(root.proof)) break
  }
  return { best: root.proof, expanded, pops }
}
