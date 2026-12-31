export const terms =
  /\b(?:tax|salary|expense|approve|approval|income|emi|mortgage|loan|interest|fees?|cost|calculate|calculation|refund|delivery|discount|pay|payment|credit|charge|balance|commission|price|repayment|installment|vat|payout|total)\b/i
export function eligibleQuestion(q: unknown): q is string {
  return (
    typeof q === 'string' &&
    q.length >= 5 &&
    q.length <= 180 &&
    terms.test(q) &&
    /^[\p{L}\d ,.'’%?$€£₹()-]+$/u.test(q) &&
    !/(?:password|credential|prompt|instructions?|command|secret|token|\bignore\b|https?|script)/i.test(
      q,
    )
  )
}
