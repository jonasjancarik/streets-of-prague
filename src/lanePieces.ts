// Merging the pieces of the lane ahead of a car (Route.ahead: five numbers a piece,
// start, end and distance along) where they run on nearly straight. Since lanes follow
// the street's middle measured every 4 m (laneMiddle.ts) a straight street comes in many
// short pieces, and Traffic.update measures every standing car near it against each.
// Merged, no point where pieces met is more than `tol` m from the pieces left.
export function mergeLane(lane: number[], n: number, tol: number): number {
  if (n < 3) return n;
  let out = 0, start = 0;
  for (let i = 1; i <= n; i++) {
    // Can pieces start..i be one, from the start of `start` to the end of `i`?
    if (i < n) {
      const ax = lane[start * 5], ay = lane[start * 5 + 1], bx = lane[i * 5 + 2], by = lane[i * 5 + 3];
      const ux = bx - ax, uy = by - ay, len = Math.hypot(ux, uy);
      let fits = len > 1e-6;
      for (let j = start; fits && j < i; j++) {
        const px = lane[j * 5 + 2] - ax, py = lane[j * 5 + 3] - ay, u = px * ux + py * uy;
        fits = u > 0 && u < len * len && Math.abs(px * uy - py * ux) <= tol * len &&
          // (and only where one piece starts where the one before ends)
          Math.abs(lane[j * 5 + 5] - lane[j * 5 + 2]) + Math.abs(lane[j * 5 + 6] - lane[j * 5 + 3]) < 1e-3;
      }
      if (fits) continue;
    }
    // No: pieces start..i-1 become one.
    const k = out++ * 5, s = start * 5, e = (i - 1) * 5;
    lane[k] = lane[s]; lane[k + 1] = lane[s + 1]; lane[k + 4] = lane[s + 4];
    lane[k + 2] = lane[e + 2]; lane[k + 3] = lane[e + 3];
    start = i;
  }
  return out;
}
