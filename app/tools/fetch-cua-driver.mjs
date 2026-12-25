#!/usr/bin/env node
// r27-computer, pinned in r28-computer (item 117; docs/COMPUTER.md, "Shipping"): fetches the pinned Cua Driver release
// for one platform, checks its SHA-256 against the pin below, and puts the program where Tauri's externalBin takes it
// (src-tauri/binaries/cua-driver-<target triple>[.exe]), so the built app carries it beside lumen-engine, where the
// engine looks for it (crates/lumen-engine/src/computer/driver.rs). Nothing is placed unless its hash is the pinned one.
// scripts/build.mjs runs it for every desktop build (Mac, Linux, Windows); a build for a phone never does.
//
// Cua Driver: github.com/trycua/cua, libs/cua-driver (the Rust driver, released as `cua-driver-rs-v<version>`), MIT.
// Only the program is taken from each archive; its SDK library, Node runtime, cursor tool, Windows UIA worker (off by
// default upstream) and GNOME helper are left out, and its perception extension (AGPL) is never fetched or shipped.
//
//   node tools/fetch-cua-driver.mjs [--target <triple>] [--from <the archive, already downloaded>] [--dry] [--force]
//
// --target   the triple to fetch for (default: this computer's, as rustc names it)
// --from     check and place an archive already on disk instead of downloading it
// --dry      say what would be fetched and where, and fetch nothing
// --force    fetch again even when the pinned program is already in place
//
// Pinning a new release: read the release's SHA256SUMS (and the hashes GitHub shows for each asset; both must agree),
// download each archive once and check it (shasum -a 256 <file>), and set VERSION and the table. Each archive's
// program is checked again after unpacking (its size is printed), and a stamp beside it (`.cua-driver-<triple>.pin`)
// says which pin placed it, so a build that already has it fetches nothing.
import { createHash } from 'node:crypto';
import { chmodSync, existsSync, mkdirSync, readFileSync, renameSync, statSync, writeFileSync } from 'node:fs';
import { arch, platform } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

export const VERSION = '0.73.4';
const BASE = `https://github.com/trycua/cua/releases/download/cua-driver-rs-v${VERSION}`;
/** Each platform's archive and its SHA-256 (the release's SHA256SUMS, checked by downloading each on 2026-12-08),
 * and the program's path inside it. A Mac's archive is one universal program (arm64 and x86_64) for both triples. */
export const PINS = {
  'aarch64-apple-darwin': {
    asset: `cua-driver-rs-${VERSION}-darwin-universal-binary.tar.gz`,
    program: 'cua-driver',
    sha256: '3090a658bc5cf700c446b56bd7075949b25ed1d4a3789c68e37a34a3025aa389',
  },
  'x86_64-apple-darwin': {
    asset: `cua-driver-rs-${VERSION}-darwin-universal-binary.tar.gz`,
    program: 'cua-driver',
    sha256: '3090a658bc5cf700c446b56bd7075949b25ed1d4a3789c68e37a34a3025aa389',
  },
  'x86_64-pc-windows-msvc': {
    asset: `cua-driver-rs-${VERSION}-windows-x86_64-binary.zip`,
    program: 'cua-driver.exe',
    sha256: 'dea8db7dc813c263534418a0b4896a7b3fd5b9df3378b028a755c5fd3720759d',
  },
  'aarch64-pc-windows-msvc': {
    asset: `cua-driver-rs-${VERSION}-windows-arm64-binary.zip`,
    program: 'cua-driver.exe',
    sha256: '8579426eaca970237194a04930d472159b0244d603ec0a7f8914aede75e3990f',
  },
  'x86_64-unknown-linux-gnu': {
    asset: `cua-driver-rs-${VERSION}-linux-x86_64-binary.tar.gz`,
    program: 'cua-driver',
    sha256: '173d5d473374457231f88721dd50781495e7cd297ab3f4c417c4713932e5435e',
  },
  'aarch64-unknown-linux-gnu': {
    asset: `cua-driver-rs-${VERSION}-linux-arm64-binary.tar.gz`,
    program: 'cua-driver',
    sha256: '021f21a412e7a56bb59f5f84503457ef7735597028395f8f0588f02da6e4939c',
  },
};
// A universal Mac build (tauri build --target universal-apple-darwin) takes the same universal program.
PINS['universal-apple-darwin'] = PINS['aarch64-apple-darwin'];

// The driver is a separate Windows process with the same pinned x64 archive
// for both compiler toolchains. Keep the staged filename specific to the target.
PINS['x86_64-pc-windows-gnu'] = PINS['x86_64-pc-windows-msvc'];

const here = dirname(fileURLToPath(import.meta.url));
const binaries = join(here, '..', 'src-tauri', 'binaries');

function arg(name) {
  const i = process.argv.indexOf(name);
  return i < 0 ? undefined : process.argv[i + 1];
}
function thisTriple() {
  const a = arch() === 'arm64' ? 'aarch64' : arch() === 'x64' ? 'x86_64' : arch();
  if (platform() === 'darwin') return `${a}-apple-darwin`;
  if (platform() === 'win32') return `${a}-pc-windows-msvc`;
  return `${a}-unknown-linux-gnu`;
}
function fail(words) {
  console.error(words);
  process.exit(1);
}

/** Where the program goes for a triple, and its stamp. */
export function placeFor(triple) {
  const exe = triple.includes('windows') ? '.exe' : '';
  return { out: join(binaries, `cua-driver-${triple}${exe}`), stamp: join(binaries, `.cua-driver-${triple}.pin`), exe };
}

const main = process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1];
if (main) {
  const triple = arg('--target') ?? thisTriple();
  const pin = PINS[triple];
  if (!pin) fail(`There is no Cua Driver pinned for ${triple}. Pinned: ${Object.keys(PINS).join(', ')}.`);
  const { out, stamp, exe } = placeFor(triple);
  const url = `${BASE}/${pin.asset}`;
  const want = `${VERSION} ${pin.sha256}`;

  if (process.argv.includes('--dry')) {
    console.log(`Cua Driver ${VERSION} for ${triple}\n  from ${url}\n  sha256 ${pin.sha256}\n  to   ${out}`);
    process.exit(0);
  }
  if (!process.argv.includes('--force') && existsSync(out) && existsSync(stamp) && readFileSync(stamp, 'utf8').trim() === want) {
    console.log(`Cua Driver ${VERSION} for ${triple}: already in place at ${out}`);
    process.exit(0);
  }

  let bytes;
  const from = arg('--from');
  if (from) {
    bytes = readFileSync(from);
  } else {
    console.log(`Cua Driver ${VERSION} for ${triple}: downloading ${url}`);
    const r = await fetch(url, { redirect: 'follow' });
    if (!r.ok) fail(`The download failed: ${r.status} ${r.statusText} (${url}).`);
    bytes = Buffer.from(await r.arrayBuffer());
  }
  const got = createHash('sha256').update(bytes).digest('hex');
  if (got !== pin.sha256) fail(`The SHA-256 is not the pinned one, so nothing was placed.\n  pinned ${pin.sha256}\n  got    ${got}`);

  mkdirSync(binaries, { recursive: true });
  // The archive is unpacked with the system's own tar (bsdtar reads zip too, on a Mac and Windows 10 and later; on
  // Linux cross-builds extract the single pinned file with Python's standard library).
  const { execFileSync } = await import('node:child_process');
  const { mkdtempSync, rmSync } = await import('node:fs');
  const dir = mkdtempSync(join(binaries, '.cua-'));
  try {
    const archive = join(dir, pin.asset);
    writeFileSync(archive, bytes);
    if (platform() === 'linux' && pin.asset.endsWith('.zip')) {
      execFileSync('python3', ['-c', 'import sys,zipfile; zipfile.ZipFile(sys.argv[1]).extract(sys.argv[2],sys.argv[3])',
        archive, pin.program, dir], { stdio: 'inherit' });
    } else {
      execFileSync('tar', ['-xf', archive, '-C', dir, pin.program], { stdio: 'inherit' });
    }
    const program = join(dir, pin.program);
    if (!existsSync(program)) fail(`The archive has no ${pin.program}.`);
    writeFileSync(out + '.part', readFileSync(program));
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
  if (!exe) chmodSync(out + '.part', 0o755);
  renameSync(out + '.part', out);
  writeFileSync(stamp, want + '\n');
  console.log(`Cua Driver ${VERSION} for ${triple}: checked and placed at ${out} (${(statSync(out).size / 1e6).toFixed(1)} MB)`);
}
