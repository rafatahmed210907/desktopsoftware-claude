/**
 * Fuzzy score: exact/prefix matches beat scattered subsequence matches.
 * Returns 0 when the query does not match at all.
 */
export function fuzzyScore(query: string, text: string): number {
  const q = query.trim().toLowerCase();
  if (!q) return 1;
  const t = text.toLowerCase();
  const index = t.indexOf(q);
  if (index >= 0) {
    return 100 - Math.min(index, 50) + (index === 0 ? 60 : 0);
  }
  let cursor = 0;
  let gaps = 0;
  for (const ch of q) {
    const found = t.indexOf(ch, cursor);
    if (found < 0) return 0;
    gaps += found - cursor;
    cursor = found + 1;
  }
  return Math.max(1, 45 - gaps);
}
