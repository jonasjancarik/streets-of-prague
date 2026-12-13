// Receiver-only neighbours supply ground to projections. They cannot publish
// GPU pages. Require the exact live ticket roster, never a count allowance.
export function routePagesReady(s) {
  const c = s.streaming;
  if (c.pending_jobs || c.failed || c.required_missing || c.collision_ready !== c.wanted) return false;
  if (c.coarse_ready === c.wanted) return true;
  const a = s.physics?.io?.cpu_admission, gpu = a?.required_render_gpu;
  const missing = c.wanted - c.coarse_ready;
  if (!(missing > 0 && missing <= 49 && a?.pending_tiles?.length === 0
    && gpu?.ready && gpu.current_packets_ready && gpu.scene_cpu_pending === false
    && gpu.unknown_packets === 0 && gpu.outstanding_bytes === 0
    && a.coarse_pending?.length === missing && a.receiver_only?.length === missing)) return false;
  const tickets = new Map();
  for (const {ticket, cpu_required, gpu_requested, gpu_reserved_bytes} of a.receiver_only) {
    if (!Array.isArray(ticket?.tile) || ticket.tile.length !== 2 || !ticket.tile.every(Number.isSafeInteger)
      || !Number.isSafeInteger(ticket.generation) || ticket.generation <= 0
      || cpu_required !== true || gpu_requested !== false || gpu_reserved_bytes !== 0) return false;
    const key = ticket.tile.join(',');
    if (tickets.has(key)) return false;
    tickets.set(key, ticket.generation);
  }
  for (const row of a.coarse_pending) {
    const t = row.ticket;
    if (!Array.isArray(t?.tile) || t.tile.length !== 2 || !t.tile.every(Number.isSafeInteger)
      || row.required !== false || row.cpu_required !== true || row.gpu_requested !== false
      || row.gpu_reserved_bytes !== 0 || row.upload_part !== null) return false;
    const key = t.tile.join(',');
    if (tickets.get(key) !== t.generation || !tickets.delete(key)) return false;
  }
  return tickets.size === 0;
}
