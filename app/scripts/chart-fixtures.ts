// These observations cover calls to axis-domain helpers, not the pixels,
// tick labels, or final layout. External helpers below are test doubles.
import type { Scenario } from '../engine/adapters/scenarios.ts'
const doubles = {
  isCategoricalAxis: '(layout,axis)=>axis==="xAxis"',
  hasDuplicate: 'xs=>new Set(xs).size!==xs.length',
  isNumber: 'v=>typeof v==="number"',
  getDomainOfDataByKey: '(data,key)=>{hits++;return data.map(d=>d[key])}',
  parseDomainOfCategoryAxis: '(supplied,domain)=>domain',
  parseSpecifiedDomain: '(a,b)=>{fallbacks++;return a||b}',
  detectReferenceElementsDomain: '(_,domain)=>domain',
  getDomainOfItemsWithSameAxis: '()=>[1,5]',
  parseErrorBarsOfAxis: '()=>null',
  getDomainOfStackGroups: '()=>[1,5]',
  _: '{isNil:x=>x==null,range:(a,b)=>Array.from({length:b-a},(_,i)=>a+i),get:()=>"left"}',
}
export function axes(pr: number, path: string): Scenario[] {
  if (!path.endsWith('generateCategoricalChart.tsx')) return []
  const calls = ['getAxisMapByAxes', 'getAxisMapByAxes.callback']
  if (pr === 3293)
    calls.push('getAxisMapByAxes.callback.callback #2', 'getAxisMapByAxes.callback.callback #3')
  if (pr === 3328) calls.push('getAxisMapByItems', 'getAxisMapByItems.callback')
  return calls.map((symbol) => {
    const items = symbol.startsWith('getAxisMapByItems')
    return {
      symbol,
      isolate: symbol.split('.')[0],
      doubles,
      title: items
        ? 'Original domain of an implicit axis with no caller default'
        : pr === 3293
          ? 'Data-domain reads for fixed endpoints'
          : 'Domain normalization calls with no explicit bounds',
      inputs: [{ mode: 'numeric' }, { mode: 'categoryX' }, { mode: 'categoryY' }],
      probe: `let hits=0,fallbacks=0
 function observe(mode){
 hits=0;fallbacks=0
 const props={layout:"horizontal",data:[{v:1},{v:5}]}
 const child={props:{axis:0,type:mode==='numeric'?'number':'category',dataKey:'v',allowDataOverflow:true,allowDuplicatedCategory:false,scale:'auto',domain:${pr === 3293 ? 'mode==="numeric"?[1,5]:undefined' : 'undefined'}}}
 const options={axes:[child],graphicalItems:[child],axisType:mode==='categoryX'?'xAxis':'yAxis',axisIdKey:'axis',Axis:{defaultProps:{allowDataOverflow:false}},dataStartIndex:0,dataEndIndex:1}
 const out=${items ? 'getAxisMapByItems' : 'getAxisMapByAxes'}(props,options)
 return ${items ? 'JSON.stringify(out[0].originalDomain)??"unspecified"' : pr === 3293 ? 'hits' : 'fallbacks'}
 }`,
    }
  })
}
