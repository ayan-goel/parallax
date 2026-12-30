// Run only through isolate.py. The OS provides isolation; VM contexts keep the
// compiler and individual modules apart and constrain imports to the manifest.
import { readFileSync } from "node:fs";
import vm from "node:vm";
import { posix as path } from "node:path";

const { compiler, files, fixture, control } = JSON.parse(readFileSync(0, "utf8"));
if (process.version !== "v24.22.1") throw Error("Unexpected Node version");
const ts = vm.runInNewContext(compiler + "\nts", {});
if (ts.version !== "5.9.3") throw Error("Unexpected TypeScript version");
const context = vm.createContext(Object.create(null), {
  codeGeneration: { strings: false, wasm: false },
});

const modules = new Map();
function register(identifier, code) {
  modules.set(identifier, new vm.SourceTextModule(code, { context, identifier }));
}
for (const [filename, source] of Object.entries(files)) {
  const compiled = ts.transpileModule(source, {
    fileName: filename,
    reportDiagnostics: true,
    compilerOptions: { module: ts.ModuleKind.ESNext, target: ts.ScriptTarget.ES2022 },
  });
  if (compiled.diagnostics.length) throw Error("Compilation failed for " + filename);
  register(filename, compiled.outputText);
}

// Bind the reviewed exports directly, excluding unrelated barrel re-exports.
const operator = "packages/core/src/types/Calculator.ts";
if (fixture.pr === 711) {
  register("packages/core/src/utils/index.ts", [
    "export { equal } from './equal';",
    "export { greaterThan } from './greaterThan';",
    "export { greaterThanOrEqual } from './greaterThanOrEqual';",
  ].join("\n"));
}
function link(specifier, referrer) {
  if (specifier === "@dinero.js/core") return modules.get(operator);
  const base = path.join(path.dirname(referrer.identifier), specifier);
  if (base === "packages/core/src/types") return modules.get(operator);
  if (base === "packages/medusa/src/utils")
    return modules.get(base + "/calculate-price-tax-amount.ts");
  const target = modules.get(base + ".ts") ?? modules.get(base + "/index.ts");
  if (!target) throw Error("Unreviewed import " + specifier);
  return target;
}

// No host functions or objects are handed to the modules.
const args = JSON.stringify(fixture.inputs);
let call = "op(...args)";
let setup = `import { ${fixture.entry} as op } from './${fixture.path.slice(0, -3)}';`;
if (fixture.pr === 711) {
  setup += "import { calculator } from './packages/calculator-number/src/calculator';";
  call = "op(...args, calculator)";
} else if (fixture.pr === 3244) {
  setup = `import Strategy from './packages/medusa/src/strategies/tax-calculation';
    const strategy = new Strategy({ featureFlagRouter: { isFeatureEnabled: () => false } });`;
  call = "strategy.calculate(...args)";
}
register("run", `
  ${setup}
  import { ${control.entry} as adjacent } from './${control.path.slice(0, -3)}';
  const results = [];
  for (const args of ${args}) {
    try {
      results.push({ value: await ${call} });
    } catch (error) {
      results.push({ error: error.name, message: error.message });
    }
  }
  const neighboring = adjacent(...${JSON.stringify(control.args)});
  export default JSON.stringify({ results, neighboring }, (_, value) => {
    if (typeof value === "number" && !Number.isFinite(value)) throw Error("Nonfinite result");
    return Object.is(value, -0) ? { number: "-0" } : value;
  });
`);
const runner = modules.get("run");
await runner.link(link);
await runner.evaluate({ timeout: 1000 });
process.stdout.write(runner.namespace.default);
