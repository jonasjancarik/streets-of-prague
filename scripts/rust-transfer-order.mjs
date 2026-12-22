// node scripts/rust-transfer-order.mjs DATA RUN_A RUN_B
// Trusted local R32 diagnostics. Check the first post-transfer weighted choices.
// The initial graph's internal order is unknown. Only use its surviving weight.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'

const [data, first, second] = process.argv.slice(2)
const read = (root, file) => readFileSync(join(root, file), 'utf8')
const lines = (root, file) => read(root, file).trim().split(/\r?\n/)
const cache = new Map()
function edges(tile) {
  if (!cache.has(tile)) {
    const { walk } = JSON.parse(read(data, 'tiles/' + tile + '.json'))
    cache.set(tile, walk.filter(e => !/^(trunk|motorway|primary)(_link)?$/.test(e.hw)).map(e => ({
      id: e.id,
      length: e.pts.slice(1).reduce((sum, [x, y], i) =>
        sum + Math.hypot(x - e.pts[i][0], y - e.pts[i][1]), 0),
    })))
  }
  return cache.get(tile)
}

function choose(list, weight) {
  for (const edge of list) {
    weight -= edge.length
    if (weight < 0) return edge.id
  }
  assert.fail('draw outside recorded graph')
}

function replay(root) {
  const rows = lines(root, 'navigation.jsonl').map(JSON.parse)
  const samples = lines(root, 'native.log').filter(l => l.includes('relocation sample'))
    .map(l => JSON.parse(l.replace(/"(draw|station_draw)":(\d+)/g, '"$1":"$2"')).fields)
    .filter(x => x.step === 354)
  const revision = samples[0].revision
  const end = rows.findIndex(x => x.tick <= 354 && x.nav.walk_edges === samples[0].count && 'Some(' + x.nav.revision + ')' === revision)
  assert(samples.every(s => s.revision === revision))
  const boarding = rows.findIndex(x => x.nav.revision === 55 && x.tick === 330)
  assert(boarding >= 0 && end > boarding)
  const trace = JSON.parse(read(root, 'trace.json'))
  assert.equal(trace.dropped_frames, 0)
  const until = trace.frames.find(x => x.physics_step === 354).at_ms
  const order = trace.startup.filter(x => x.name.startsWith('navigation_install_') && x.start_ms < until)
    .map(x => x.name.slice('navigation_install_'.length))
  const since = new Map()
  let active
  for (let i = boarding; i <= end; i++) {
    const nav = rows[i].nav
    const keys = new Set([...nav.tiles.map(t => t.tile), ...nav.metadata.ready_tiles].map(t => t.join('_')))
    active = new Map()
    for (const tile of [...keys].sort((a, b) => order.lastIndexOf(a) - order.lastIndexOf(b))) {
      for (const edge of edges(tile)) {
        const previous = active.get(edge.id)
        if (previous) assert.equal(previous.length, edge.length)
        else active.set(edge.id, edge)
      }
    }
    for (const id of since.keys()) if (!active.has(id)) since.delete(id)
    for (const id of active.keys()) if (!since.has(id)) since.set(id, i)
  }
  const graph = [...active.values()].sort((a, b) => since.get(a.id) - since.get(b.id))
  const split = graph.findIndex(e => since.get(e.id) > boarding)
  assert(split > 0)
  const suffix = graph.slice(split)
  const stable = [...suffix].sort((a, b) => a.id < b.id ? -1 : a.id > b.id ? 1 : 0)
  const total = list => list.reduce((s, edge) => s + edge.length, 0)
  const prefix = total(graph.slice(0, split))
  const sum = total(graph)
  const picks = []
  for (const sample of samples) {
    assert.equal(graph.length, sample.count)
    assert(Math.abs(sum - sample.total) < 1e-6)
    if (sample.ordinal < split) continue
    const buf = Buffer.alloc(8)
    buf.writeBigUInt64LE(BigInt(sample.draw))
    const target = buf.readDoubleLE() * sample.total - prefix
    assert.equal(graph[sample.ordinal].id, sample.edge)
    assert.equal(choose(suffix, target), sample.edge)
    picks.push({ slot: sample.slot, generation: sample.generation, station: sample.station_draw, draw: sample.draw, actual: sample.edge, stable: choose(stable, target) })
  }
  assert(picks.length > 0)
  console.log(root, { split, added: suffix.length, draws: samples.length, verified: picks.length })
  return { picks, stable, prefix }
}

const a = replay(first)
const b = replay(second)
assert.deepEqual(a.stable, b.stable)
assert(Math.abs(a.prefix - b.prefix) < 1e-6)
let common = 0
let changed = 0
for (const x of a.picks) {
  const y = b.picks.find(p => p.slot === x.slot && p.generation === x.generation && p.draw === x.draw && p.station === x.station)
  if (!y) continue
  common++
  if (x.actual !== y.actual) changed++
  assert.equal(x.stable, y.stable)
}
assert(common > 0)
console.log({ common, changed, changedWithSortedSuffix: 0 })
