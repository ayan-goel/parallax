import { axes } from './chart-fixtures.ts'
// Public, historical change experiment only. No scenario names or access to
// this file are included in the app. Mocks describe only the chosen projection.
import type { Scenario } from '../engine/adapters/scenarios.ts'
const react =
  'const React={createElement:(type,props,...children)=>({type,props,children})}; export default React; export const forwardRef=f=>f'
const styles =
  "export const useComponentDefaultProps=(name,defaults,props)=>({...defaults,...props}); export const createStyles=f=>()=>({classes:{icon:f({dir:'rtl'}).icon.transform}})"
const mocks = { react: react, '@mantine/styles': styles }
export function scenarios(pr: number, path: string): Scenario[] {
  switch (pr) {
    case 3293:
    case 3328:
      return axes(pr, path)
    case 337:
      return [
        {
          symbol: 'parallel',
          title: 'Parallel worker · identity callback, compare entire returned list',
          inputs: [
            { limit: 1, items: [] },
            { limit: 1, items: [1] },
            { limit: 2, items: [1, 2] },
          ],
          probe: 'async function observe(n,items){return parallel(n,items,async v=>v)}',
          aliases: { radashi: 'library.ts' },
        },
      ]
    case 383:
      return [
        {
          symbol: 'range',
          title: 'Enumerated range · identity mapper, positive unit step',
          inputs: [
            { start: 0, end: 3 },
            { start: 1, end: 5 },
            { start: -2, end: 2 },
            { start: 0, end: 0 },
          ],
          probe: 'function observe(a,b){return Array.from(range(a,b))}',
          aliases: { radashi: 'library.ts' },
        },
      ]
    case 4791:
      return ['createTable', 'createTable.getCanSomeRowsExpand'].map((symbol) => ({
        symbol,
        title: 'Can any row expand? · page and full row fixtures',
        inputs: [
          { page: false, hidden: true },
          { page: true, hidden: false },
          { page: false, hidden: false },
        ],
        probe: `function observe(a,b){const row=x=>({getCanExpand:()=>x}),page=[row(a)];return Expanding.createTable({getRowModel:()=>({flatRows:page}),getPrePaginationRowModel:()=>({flatRows:[...page,row(b)]})}).getCanSomeRowsExpand()}`,
      }))
    case 5049:
      return ['filterRowModelFromLeafs', 'filterRowModelFromLeafs.recurseFilterRows'].map((symbol) => ({
        symbol,
        title: 'Flat filtered row count · minimal table, no features',
        inputs: [{ show: true }, { show: false }],
        probe: `function observe(show){return filterRowModelFromLeafs([{id:"a",index:0,depth:0,original:{firstName:"Ada"},subRows:[]}],()=>show,{options:{},_features:[]}).flatRows.length}`,
      }))
    case 3068:
      return ['useTimeAgo', 'useTimeAgo.callback'].map((symbol) => ({
        symbol,
        title: 'Relative-time output · fixed time, synchronous ref unwrapping',
        inputs: [{ delta: -59000 }, { delta: 59000 }, { delta: 2000 }],
        probe: 'function observe(delta){return useTimeAgo(1600000000000+delta,{showSecond:true}).value}',
        mocks: {
          'vue-demi': 'export const computed=f=>({get value(){return f()}})',
          '@vueuse/shared': 'export const toValue=v=>typeof v==="function"?v():v?.value??v',
          '../useNow': 'export const useNow=()=>({now:{value:1600000000000}})',
        },
      }))
    case 3456:
      return [
        {
          symbol: 'callback',
          title: 'Pagination spacing prop · theme size 16, shallow React elements',
          inputs: [{ spacing: 0 }, { spacing: 1 }, { spacing: 8 }],
          probe: 'function observe(spacing){return Pagination({total:3,spacing},null).props.spacing}',
          mocks: {
            ...mocks,
            '@mantine/hooks': 'export const usePagination=()=>({range:[1,2,3],active:1})',
            '../Group/Group': 'export const Group="Group"',
            './DefaultItem/DefaultItem': 'export const DefaultItem="Item"',
            './Pagination.styles':
              'export default ()=>({classes:{},theme:{spacing:{},fn:{size:()=>16}}})',
          },
        },
      ]
    case 3809:
      return path.endsWith('styles.tsx')
        ? []
        : ['createEdgeComponent', 'createEdgeComponent.callback'].map((symbol) => ({
            symbol,
            title: 'Edge icon class prop · RTL style marker, shallow React elements',
            inputs: [{ size: 16 }, { size: 24 }],
            probe: `function observe(size){const Edge=createEdgeComponent({icon:'Icon',name:'Next',action:'onNext',type:'next'}); return Edge({size},null).children[0].props.className??'absent'}`,
            mocks: {
              ...mocks,
              '@mantine/utils': 'export const createPolymorphicComponent=c=>c',
              '../Pagination.context':
                'export const usePaginationContext=()=>({stylesApi:{size:16},active:1,total:3})',
              '../PaginationControl/PaginationControl': 'export const PaginationControl="Control"',
              '../Pagination.icons':
                'export const PaginationNextIcon="N",PaginationPreviousIcon="P",PaginationFirstIcon="F",PaginationLastIcon="L",getIconSize=size=>size',
            },
          }))
    default:
      return []
  }
}
