import type { Atom } from '../types.ts'

// Only selected example parameters may be surfaced. No arbitrary strings,
// environment variables, identifiers, nested records or getter results.
const visible =
  /^(?:amount|balance|year|years|months|age|quantity|rate|annualRate|price|cartValue|subtotal|total|target|contribution|principal|deliveryDistance|distance|numberOfItems|items|orderTime|salary|gross|income|baseSalary|threshold|member|isMember|period|currency|from|to|limit|requested|charge|units|hours|days|familyStatus|children|spouseIncome|isMarried|married|status)$/i
const label =
  /^(?:[A-Z]{3}|year|month|day|week|hour|fortnight|single|singleParent|marriedOne|marriedTwo|[0-9]{4}-[0-9]{2}-[0-9]{2}(?:T[0-9:.Z+-]+)?)$/
export type ObservationContext = Record<string, Atom>
export function readContext(value: unknown): ObservationContext | undefined {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return
  const pairs = Object.entries(value)
  if (
    !pairs.length ||
    pairs.length > 12 ||
    pairs.some(
      ([k, v]) =>
        !visible.test(k) ||
        !(typeof v === 'boolean' || Number.isFinite(v) || (typeof v === 'string' && label.test(v))),
    )
  )
    return
  return Object.fromEntries(pairs)
}

// The marker runs only inside the guest. Multiple entries may have different
// inputs, so never attach a single invocation to a multi-call observation.
export const captureInGuest = `
globalThis.__px_observe=(names,args)=>{
 if(globalThis.__px_args!==undefined){globalThis.__px_args=null;return}
 const out=Object.create(null)
 function add(k,v){
   if(!${visible}.test(k)||Object.keys(out).length>=12)return;
   if(typeof v==='boolean'||Number.isFinite(v)&&!Object.is(v,-0)||typeof v==='string'&&${label}.test(v))out[k]=v;
 }
 for(let i=0;i<args.length;i++){
   const arg=args[i];
   if(args.length===1&&arg&&typeof arg==='object'&&Object.getPrototypeOf(arg)===Object.prototype){
     for(const k of Object.keys(arg).slice(0,80)){
       if(!${visible}.test(k))continue;
       const d=Object.getOwnPropertyDescriptor(arg,k);
       if(d&&Object.hasOwn(d,'value'))add(k,d.value);
     }
   }else add(names[i],arg);
 }
 globalThis.__px_args=out
};`
