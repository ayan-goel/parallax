import type { Pair } from './types.ts'
export const presets: Record<string, Pair> = {
  'Shipping fees': {
    before: `export function shipping(
  subtotal: number,
  member: boolean
): number {
  if (member && subtotal > 100) return 0;
  return 8;
}`,
    after: `export function shipping(
  subtotal: number,
  member: boolean
): number {
  if (member && subtotal >= 100) return 0;
  return 6;
}`,
    options: { domains: { subtotal: { min: 0, max: 200 } }, unit: 'usd' },
  },
  'Transfer limit': {
    before: `export function transfer(
  amount: number
): string {
  if (amount <= 0) return "Invalid";
  if (amount > 500) return "Declined";
  return "Approved";
}`,
    after: `export function transfer(
  amount: number
): string {
  if (amount < 0) return "Invalid";
  if (amount > 750) return "Declined";
  return "Approved";
}`,
    options: { domains: { amount: { min: -5, max: 1000 } } },
  },
  Rounding: {
    before: `export function serviceFee(cents: number) {
  return Math.floor(cents * 0.03);
}`,
    after: `export function serviceFee(cents: number) {
  return Math.ceil(cents * 0.03);
}`,
    options: { domains: { cents: { min: 0, max: 100 } }, unit: 'cents' },
  },
  'Equivalent rewrite': {
    before: `export function available(
  balance: number,
  debit: number
) {
  return balance >= debit;
}`,
    after: `export function available(
  balance: number,
  debit: number
) {
  return !(debit > balance);
}`,
    options: { domains: { balance: { min: 0, max: 100 }, debit: { min: 0, max: 100 } } },
  },
}
