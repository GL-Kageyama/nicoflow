function matchesEntry(entry, { id, authorId }, mapId) {
  const comment = entry?.comment ?? entry;
  const entryId = mapId ?? entry?.id ?? comment?.id;
  const entryAuthorId =
    entry?.authorId
    ?? comment?.author?.id
    ?? entry?.comment?.author?.id;
  return id ? entryId === id : authorId ? entryAuthorId === authorId : false;
}

function mapIds(map, criteria) {
  return [...(map ?? [])]
    .filter(([id, entry]) => matchesEntry(entry, criteria, id))
    .map(([id]) => id);
}

function listIds(list, criteria) {
  return (list ?? [])
    .filter((entry) => matchesEntry(entry, criteria))
    .map((entry) => entry.id ?? entry.comment?.id)
    .filter(Boolean);
}

export function collectDeleteTargets(state, criteria) {
  const activeIds = mapIds(state?.active, criteria);
  const pinIds = listIds(state?.pins, criteria);
  const fixedIds = mapIds(state?.fixedActive, criteria);
  const queueIds = listIds(state?.queue, criteria);
  const pinQueueIds = listIds(state?.pinQueue, criteria);
  return {
    activeIds,
    pinIds,
    fixedIds,
    queueIds,
    pinQueueIds,
    allIds: new Set([
      ...activeIds,
      ...pinIds,
      ...fixedIds,
      ...queueIds,
      ...pinQueueIds,
    ]),
  };
}

export function rememberLimited(set, value, limit = 4096) {
  if (!set || !value || limit < 1) return;
  set.delete(value);
  set.add(value);
  while (set.size > limit) {
    set.delete(set.values().next().value);
  }
}
