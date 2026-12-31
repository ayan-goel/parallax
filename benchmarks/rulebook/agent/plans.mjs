// These are the Codex-written one-off call plans. Only the fixed input
// transport and the replay verifier run in Node. All source and test-double
// programs below are strings compiled into the offline QuickJS guest.
const absent = 'A transport that records an attempted handoff and never supplies a remote result.'
const angular = { '@angular/core': 'export function Injectable(){return function(){}}' }
const methods = ['calculateAnnuityTotal', 'calculateLinearTotal']
const taxModule = 'server/src/taxCalc.ts'
const payment = 'src/app/services/maxcalculations.service.ts'
export const plans = [
  {
    id: 1,
    path: 'src/features/taxCalculator/hooks/UseTaxCalculator.tsx',
    symbol: 'UseTaxCalculator.BirCalculator',
    csv: 'src/assets/sss.csv',
    reference: [
      'src/features/taxCalculator/TaxDashboard.tsx',
      'src/features/taxCalculator/components/InputCard.tsx',
    ],
    scope:
      'Default employed person, monthly basic salary in Philippine pesos, zero untaxable income. Observe the monthly BIR tax component. Annual income would be a different input.',
    standIns: [
      'The raw CSV import is served from the real table at the same revision. No deductions or rates are mocked.',
    ],
    params: ['monthlySalary'],
    cases: [[50000]],
    controls: [[10000], [60000]],
    probe:
      'function observe(monthlySalary){ return UseTaxCalculator().IncomeTaxCalculator(monthlySalary,0).BirContribution }',
    flow: 'number',
  },
  {
    id: 2,
    path: taxModule,
    symbol: 'computeTax',
    reference: ['server/test/taxCalc.test.ts'],
    scope:
      'Indian tax year 2026–27. Annual salary in rupees, both regimes, project defaults including age 30, resident, no other income or additional deductions. Observe total_tax.',
    standIns: [],
    params: ['salary', 'regime'],
    cases: [
      [50000, 'new'],
      [50000, 'old'],
    ],
    controls: [
      [2075000, 'new'],
      [2000000, 'old'],
    ],
    probe: 'function observe(salary,regime){return computeTax({salary},regime).total_tax}',
    flow: 'total_tax',
  },
  {
    id: 3,
    path: 'src/app/services/tax-calculator.service.ts',
    symbol: 'TaxCalculatorService.calculateTax',
    method: 'TaxCalculatorService',
    scope:
      'Gross annual salary reaches an HTTP client. The tax computation is outside this TypeScript project.',
    standIns: [
      absent,
      'The original method runs on a synthetic class receiver. Angular injection and the UI are omitted.',
    ],
    params: ['grossAnnualSalary'],
    cases: [[50000]],
    controls: [],
    probe: `function observe(grossAnnualSalary){
     const api=new TaxCalculatorService()
     api.http={post:(_,body)=>{throw new Error("External tax service required")}}
     return api.calculateTax(grossAnnualSalary)
   }`,
    boundary: true,
  },
  {
    id: 4,
    path: 'src/app/services/monthly-payment-calc.service.ts',
    symbol: 'MonthlyPaymentCalcService.sendCalculatorData',
    method: 'MonthlyPaymentCalcService',
    reference: ['src/app/components/monthly-payment-calc/monthly-payment-calc.component.ts'],
    scope:
      'A sample home price and down payment make the loan amount concrete. The TypeScript client forwards the form to a separate payment service.',
    standIns: [
      absent,
      'Synthetic Angular receiver and form, 250000 home price and 50000 down payment, 20 percent. No backend response.',
    ],
    params: ['mortgageAmount', 'interestRate', 'mortgageTerm'],
    cases: [[200000, 5, 30]],
    controls: [],
    probe: `function observe(mortgageAmount,interestRate,mortgageTerm){
    const api=new MonthlyPaymentCalcService()
    api.htttpClient={post:()=>{throw new Error("External mortgage service required")}}
    return api.sendCalculatorData({mortgageAmount,interestRate,mortgageTerm,homePrice:250000,downPayment:50000,downPaymentPercent:20})
   }`,
    boundary: true,
  },
  ...methods.map((name, index) => ({
    id: 5,
    path: payment,
    symbol: 'MaxcalculationsService.' + name,
    mocks: angular,
    reference: ['src/app/max-calc/max-calc.component.ts', 'src/app/max-calc/max-calc.component.html'],
    scope: index
      ? 'Linear schedule, first month only.'
      : 'Level annuity monthly payment, rounded by the service.',
    standIns: [
      'Angular injection decorator is inert. A synthetic form supplies the requested euro principal, annual percentage and term in years. UI validation and rate selection are skipped.',
    ],
    params: ['loanAmount', 'interestRate', 'loanTerm'],
    cases: [[200000, 5, 30]],
    controls: [[180000, 5, 30]],
    probe:
      'function observe(loanAmount,interestRate,loanTerm){const fields={loanAmount,interestRate,loanTerm};const form={get:k=>({value:fields[k]})};return new MaxcalculationsService().' +
      name +
      '(form).monthlyPayment}',
    flow: 'monthlyPayment',
  })),
  {
    id: 6,
    path: 'src/lib/calculation.ts',
    symbol: 'calculateEMI',
    scope: 'Principal, annual percent and 60 monthly periods. Observe the rounded monthly instalment.',
    standIns: [],
    params: ['principal', 'annualPercent', 'months'],
    cases: [[100000, 8, 60]],
    controls: [
      [200000, 8, 60],
      [100000, 8, 48],
    ],
    probe: 'function observe(principal,rate,months){return calculateEMI(principal,rate,months).emi}',
    flow: 'emi',
  },
  {
    id: 7,
    path: 'src/app/emi-form/emi-form.component.ts',
    symbol: 'EmiFormComponent.calculateTotalAmount',
    method: 'EmiFormComponent',
    reference: [
      'src/app/emi-form/emi-form.component.html',
      'src/app/emi/emi.component.ts',
      'src/app/emi/emi.component.html',
    ],
    scope: 'Only the five annual chart totals. A monthly instalment cannot be inferred from these.',
    standIns: [
      'Synthetic receiver with a 100000 bike price, zero down payment, empty model, five-year tenure and inert logging. No Angular UI.',
    ],
    params: ['price', 'annualPercent'],
    cases: [[100000, 8]],
    controls: [[100000, 10]],
    probe: `const console={log(){}}
   function observe(price,rate){const c=new EmiFormComponent();c.selectedModelPrice=price;c.bikeDp=0;c.model={tenure:5};c.calculateTotalAmount(rate);return c.lineChartData}`,
    boundary: true,
  },
  {
    id: 8,
    path: 'src/backend/api/decide-report.ts',
    symbol: 'DecideReport.answer',
    sources: [
      'src/libs/decisions.ts',
      'src/libs/users.ts',
      'src/libs/http.ts',
      'src/types/index.ts',
      'src/types/guards.ts',
      'src/types/http.ts',
      'src/types/decision.ts',
      'src/types/expense.ts',
      'src/types/user.ts',
      'src/types/report.ts',
    ],
    supporting: [
      ['src/libs/users.ts', 'requireManager'],
      ['src/libs/users.ts', 'readUser'],
      ['src/libs/decisions.ts', 'parseDecision'],
    ],
    scope:
      'Synthetic manager submitting an approval of another person’s pending expense report. The local handler accepts and dispatches the decision. No assertion of live access, durable completion or payment.',
    standIns: [
      'Inert handler base, logger, configuration and infrastructure imports. The original role parser, manager check, body parser and decision validation are linked.',
      'A synthetic user context replaces upstream identity verification. The in-memory store has one pending report and a placeholder workflow handle. The workflow client records a send and does no network I/O. Time is excluded from the projection.',
    ],
    bridge: `export {readUser,requireManager} from "./users"
   export {readJsonBody,RequestError} from "./http"
   export {parseDecision} from "./decisions"
   export class ApiHandler {}
   export const requireEnv=()=>"fixture"
   export class ReportStore{
     async find(){return {employee:globalThis.caseOwner,status:"PENDING"}}
     async findTaskToken(){return "in-memory"}
   }`,
    mocks: {
      '@aws-sdk/client-sfn': `export class InvalidToken extends Error {}
     export class TaskDoesNotExist extends Error {}
     export class TaskTimedOut extends Error {}
     export class SendTaskSuccessCommand{constructor(public input){}}
     export class SFNClient{async send(command){globalThis.observedSend=JSON.parse(command.input.output).status}}`,
    },
    params: ['group', 'employee'],
    cases: [['managers', 'colleague']],
    controls: [
      ['managers', 'reviewer'],
      ['employees', 'colleague'],
    ],
    probe: `async function observe(group,employee){
     globalThis.caseOwner=employee;globalThis.observedSend="none"
     const input={pathParameters:{id:"sample"},body:JSON.stringify({decision:"APPROVED"}),requestContext:{authorizer:{jwt:{claims:{username:"reviewer","cognito:groups":"["+group+"]"}}}}}
     try{
       const result=await new DecideReport().answer(input,{info(){}})
       return {status:result.status,decision:result.body.status,dispatch:globalThis.observedSend}
     } catch(e){
       if(!(e instanceof RequestError))throw e
       return {status:e.status,dispatch:globalThis.observedSend}
     }
   }`,
    flow: 'handler',
  },
  {
    id: 9,
    path: 'src/domain/rolePolicy.ts',
    symbol: 'rolePolicyByCode',
    reference: ['src/types.ts'],
    scope:
      'Return the defined APPROVER role from the default policy. No MANAGER role or established mapping from a job title. No live authorization or decision is inferred.',
    standIns: [],
    params: ['role'],
    cases: [['APPROVER']],
    controls: [['REQUESTER']],
    probe: 'function observe(role){return rolePolicyByCode(role).code}',
    boundary: true,
  },
  {
    id: 10,
    path: 'frontend/app/page.tsx',
    symbol: 'Home.approveExpense',
    local: true,
    scope:
      'The client attempts an approval request. The decision belongs to a separate Python backend outside this TypeScript trial.',
    standIns: [
      absent,
      'Isolated original event handler, fictional item, empty client state, inert UI refresh and a captured message. No account or real service.',
    ],
    params: ['exampleId'],
    cases: [[1]],
    controls: [],
    probe: `const API="",token="",loadTeamExpenses=()=>{}
   let message
   const setMessage=x=>{message=x}
   const fetch=async()=>{throw new Error("Offline")}
   async function observe(id){message="";await approveExpense(id);return message}`,
    boundary: true,
  },
]
