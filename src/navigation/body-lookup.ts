/**
 * Maps a stable body key ("sun", "earth", ...) to its index in the StateFrame body list. The key is
 * matched against `BodyDescriptor.id` case-insensitively: exact match first, then an id that starts
 * with `key` followed by a non-letter ("earth-barycenter"), so the real Worker's ids remain usable.
 */
export function resolveBodyIndex(bodyIds: readonly string[], key: string): number {
  const k = key.toLowerCase();
  const exact = bodyIds.findIndex((id) => id.toLowerCase() === k);
  if (exact >= 0) return exact;
  return bodyIds.findIndex((id) => {
    const lower = id.toLowerCase();
    return lower.startsWith(k) && !/[a-z]/.test(lower.charAt(k.length));
  });
}
