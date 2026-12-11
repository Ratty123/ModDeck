export interface BlockUpdatePreview {
  matched: boolean;
  matchCount: number;
  updatedDescription: string;
}

/**
 * Replaces an exact previous reusable block snippet inside a mod's BBCode description
 * with the updated block content. Matching exact text keeps Nexus mod pages free of
 * artificial marker syntax while still supporting bulk cross-mod block updates.
 */
export function applyReusableBlockReplacement(
  description: string,
  previousContent: string,
  nextContent: string,
): BlockUpdatePreview {
  if (!previousContent || previousContent === nextContent) {
    return {
      matched: false,
      matchCount: 0,
      updatedDescription: description,
    };
  }

  const normalizedDesc = description.replace(/\r\n/g, '\n');
  const normalizedPrev = previousContent.replace(/\r\n/g, '\n');
  const normalizedNext = nextContent.replace(/\r\n/g, '\n');

  let count = 0;
  let idx = normalizedDesc.indexOf(normalizedPrev);
  if (idx === -1) {
    return {
      matched: false,
      matchCount: 0,
      updatedDescription: description,
    };
  }

  let result = '';
  let cursor = 0;
  while (idx !== -1) {
    result += normalizedDesc.slice(cursor, idx) + normalizedNext;
    cursor = idx + normalizedPrev.length;
    count++;
    idx = normalizedDesc.indexOf(normalizedPrev, cursor);
  }
  result += normalizedDesc.slice(cursor);

  return {
    matched: true,
    matchCount: count,
    updatedDescription: result,
  };
}
