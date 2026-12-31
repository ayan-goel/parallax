// Repeats must agree within a revision. A different value between revisions
// is allowed because this experiment measures access, not correctness.
export function assess(record) {
  if (record?.reviewed !== true) return false
  const first = record.base?.[0]
  return [record.base, record.head].every(
    (side) =>
      Array.isArray(side) &&
      side.length === 2 &&
      side.every(
        (x) =>
          x?.reached === true &&
          !!x.input &&
          x.input === first?.input &&
          !!x.outer &&
          x.outer === first.outer &&
          typeof x.observed === 'string' &&
          x.observed.length > 0 &&
          x.observed === x.traced &&
          x.observed === side[0]?.observed,
      ),
  )
}

// The better baseline is chosen on total pairs. Picking a different
// baseline for each case would change the registered comparison.
export function score(a, b, c, applications) {
  const gain = c - Math.max(a, b)
  return { a, b, c, applications, gain, pass: c >= 8 && applications >= 3 && gain >= 3 }
}
