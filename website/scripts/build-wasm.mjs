import { execFile, spawnSync } from 'node:child_process';
import { mkdir, readFile, stat, writeFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import { promisify } from 'node:util';
import { fileURLToPath } from 'node:url';
import { componentEntries } from '../src/data/components.ts';

const execFileAsync = promisify(execFile);
const websiteRoot = fileURLToPath(new URL('../', import.meta.url));
const repositoryRoot = resolve(websiteRoot, '..');
const cacheRoot = resolve(websiteRoot, 'node_modules/.cache/vgui-wasm');
const cargo = process.platform === 'win32' ? 'cargo.cmd' : 'cargo';
const bindgen = 'wasm-bindgen';
const profile = process.argv.includes('--dev') ? 'wasm-dev' : 'release';
const requested = process.env.VGUI_EXAMPLES?.split(',').map((name) => name.trim()).filter(Boolean);
const examples = [
  { package: 'vgui', example: 'counter' },
  { package: 'vgui-shadcn', example: 'themed_view' },
  ...componentEntries.map(({ example }) => ({ package: 'vgui-shadcn', example })),
].filter(({ example }) => !requested || requested.includes(example));

function runCargo(args) {
  const result = spawnSync(cargo, args, { cwd: repositoryRoot, stdio: 'inherit' });
  if (result.error) throw result.error;
  if (result.status !== 0) process.exit(result.status ?? 1);
}

const lockfile = await readFile(resolve(repositoryRoot, 'Cargo.lock'), 'utf8');
const bindgenVersion = lockfile.match(/name = "wasm-bindgen"\nversion = "([^"]+)"/)?.[1];
if (!bindgenVersion) throw new Error('Cannot determine wasm-bindgen version from Cargo.lock.');

const cliResult = spawnSync(bindgen, ['--version'], { encoding: 'utf8' });
if (cliResult.error) throw cliResult.error;
if (cliResult.status !== 0) process.exit(cliResult.status ?? 1);
const cliVersion = cliResult.stdout.trim().split(/\s+/)[1];
if (cliVersion !== bindgenVersion) {
  throw new Error(`wasm-bindgen CLI ${cliVersion} does not match Cargo.lock ${bindgenVersion}. Install it with: cargo install wasm-bindgen-cli --version ${bindgenVersion} --locked`);
}

const uniqueExamples = [...new Map(examples.map((item) => [item.example, item])).values()];
const examplesByPackage = new Map();
for (const example of uniqueExamples) {
  const packageExamples = examplesByPackage.get(example.package) ?? [];
  packageExamples.push(example.example);
  examplesByPackage.set(example.package, packageExamples);
}

for (const [packageName, names] of examplesByPackage) {
  const selection = names.flatMap((name) => ['--example', name]);
  runCargo([
    '+nightly',
    'build',
    '--target',
    'wasm32-unknown-unknown',
    '-p',
    packageName,
    ...selection,
    '--profile',
    profile,
    '--locked',
  ]);
}

await mkdir(cacheRoot, { recursive: true });

async function outputsExist(output, example) {
  try {
    await stat(resolve(output, `${example}.js`));
    await stat(resolve(output, `${example}_bg.wasm`));
    return true;
  } catch (error) {
    if (error.code === 'ENOENT') return false;
    throw error;
  }
}

async function isCurrent({ example, output, cacheFile, wasmStat }) {
  if (!(await outputsExist(output, example))) return false;

  try {
    const cache = JSON.parse(await readFile(cacheFile, 'utf8'));
    return cache.version === 1
      && cache.profile === profile
      && cache.bindgen === bindgenVersion
      && cache.wasmMtimeMs === wasmStat.mtimeMs
      && cache.wasmSize === wasmStat.size;
  } catch (error) {
    if (error.code === 'ENOENT' || error instanceof SyntaxError) return false;
    throw error;
  }
}

async function generate({ example, wasm, output }) {
  await execFileAsync(bindgen, [
    '--target',
    'web',
    '--out-dir',
    output,
    '--out-name',
    example,
    '--no-typescript',
    wasm,
  ], { cwd: repositoryRoot });

  await stat(resolve(output, `${example}.js`));
  await stat(resolve(output, `${example}_bg.wasm`));
}

const pending = [];
for (const { example } of uniqueExamples) {
  const output = resolve(websiteRoot, `public/wasm/${example}`);
  const wasm = resolve(
    repositoryRoot,
    `target/wasm32-unknown-unknown/${profile}/examples/${example}.wasm`,
  );
  const cacheFile = resolve(cacheRoot, `${example}.json`);
  pending.push({ example, output, wasm, cacheFile, wasmStat: await stat(wasm) });
}

let nextIndex = 0;
let generated = 0;
let skipped = 0;
let stop = false;
const concurrency = Math.min(4, pending.length);

async function worker() {
  while (!stop) {
    const index = nextIndex++;
    if (index >= pending.length) return;

    const item = pending[index];
    if (await isCurrent(item)) {
      skipped++;
      continue;
    }

    try {
      await generate(item);
      await writeFile(item.cacheFile, JSON.stringify({
        version: 1,
        profile,
        bindgen: bindgenVersion,
        wasmMtimeMs: item.wasmStat.mtimeMs,
        wasmSize: item.wasmStat.size,
      }));
      generated++;
      console.log(`WASM ${item.example} added to website/public/wasm/${item.example}.`);
    } catch (error) {
      stop = true;
      throw error;
    }
  }
}

const results = await Promise.allSettled(Array.from({ length: concurrency }, worker));
const failure = results.find((result) => result.status === 'rejected');
if (failure) {
  console.error(failure.reason instanceof Error ? failure.reason.message : failure.reason);
  process.exit(1);
}

console.log(`WASM ${profile}: ${generated} generated, ${skipped} up to date.`);
