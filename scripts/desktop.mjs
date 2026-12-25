// Local host only. Build the sidecars before Tauri, without packaging or publishing.
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../', import.meta.url));
const app = join(root, 'app');
const env = { ...process.env, LUMEN_SHELL: 'tauri', LUMEN_DEBUG: '0' };
for (const name of Object.keys(env)) {
  if (/^(LUMEN_(ACCOUNT|UPDATE|RELEASE|BETA_|ANALYTICS|PUSH|LIVE_|CLOUD_)|COMMUNITY_ANALYTICS_URL|TAURI_SIGNING)/.test(name)) delete env[name];
}
const run = (cmd,args,cwd=root) => execFileSync(cmd,args,{ cwd,env,stdio:'inherit' });
const read = (cmd,args) => execFileSync(cmd,args,{ cwd:root,env,encoding:'utf8' });
const host = read('rustc',['-vV']).match(/^host: (\S+)/m)?.[1];
if (!host || env.CARGO_BUILD_TARGET) throw Error('Use a native host toolchain without CARGO_BUILD_TARGET.');
const target = JSON.parse(read('cargo',['metadata','--format-version','1','--no-deps','--locked'])).target_directory;
run(process.execPath, ['node_modules/vite/bin/vite.js','build'], app);
run(process.execPath, ['app/tools/fetch-cua-driver.mjs','--target',host]);
run('cargo',['build','--locked','-p','lumen-engine','--bin','lumen-engine']);
const bin = join(app,'src-tauri','binaries');
mkdirSync(bin,{recursive:true});
const ext = process.platform === 'win32' ? '.exe' : '';
copyFileSync(join(target,'debug','lumen-engine'+ext),join(bin,'lumen-engine-'+host+ext));
env.TAURI_CONFIG = JSON.stringify({identifier:'fyi.nnx.lumen.community',productName:'Lumen Community'});
run('cargo',['build','--locked','-p','lumen-next','--features','tauri/custom-protocol']);
console.log('Built',join(target,'debug','lumen-next'+ext));
