// Path of Building's gem text has line breaks of two kinds, written the same way: breaks between
// statements ("Supported Skills become usable after you have moved 10 metres" / "Supported Skills
// become unusable again after use") and breaks that only wrap a long sentence for its tooltip.
// Doryani wraps text itself, so the second kind is joined and the first kind kept.

/** Words a statement doesn't end on: a line ending in one carries on into the next. */
const OPEN =
  /(?:^|\s)(?:a|an|the|and|or|but|to|of|for|with|by|per|from|in|on|at|as|into|than|that|which|when|while|if|within|against|is|are|be|has|have|deal|deals|dealing|gain|gains|grants|more|less|increased|reduced|additional|equal|other|their|your|you|up|not|no|also|can|cannot|causes?|instead|supported|total|inflict|upfront|elemental|unique|main|bow|maximum|base|all|any|each|every|this|these|those|its|it)$/i;

/** The start of a new statement: a capitalized word, then a second word. */
const OPENS = /^[A-Z][A-Za-z'’-]*\s+\S/;

/** One line of gem text as the statements in it, each to be shown on its own line. */
export function statements(line: string): string[] {
  const out: string[] = [];
  for (const part of line.split(/\s*\n\s*/).filter(Boolean)) {
    const last = out[out.length - 1];
    if (last === undefined || (OPENS.test(part) && !/[,:;]$/.test(last) && !OPEN.test(last))) out.push(part);
    else out[out.length - 1] = `${last} ${part}`;
  }
  return out;
}
