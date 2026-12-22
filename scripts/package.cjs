'use strict';
const fs=require('node:fs');
const path=require('node:path');
const rcedit=require('rcedit');
const root=path.resolve(__dirname,'..');
const electron=path.join(root,'node_modules','electron','dist');
const dist=process.argv.includes('--install')
  ? path.join(process.env.LOCALAPPDATA,'Programs','Super Terminal')
  : path.join(root,'build','Super Terminal');
const target=path.join(dist,'resources','app');
const pkg=require('../package.json');
const marker=path.join(dist,'super-terminal-install.txt');
function copy(rel) {
  const origin=path.join(root,rel),dest=path.join(target,rel);
  fs.mkdirSync(path.dirname(dest),{recursive:true});
  fs.cpSync(origin,dest,{recursive:true,filter:src=>!/\.(map|pdb|ts)$/.test(src)});
}
async function run() {
  if(process.platform!=='win32'||process.arch!=='x64')throw new Error('Paket ini untuk Windows x64.');
  if (fs.existsSync(dist) && (fs.lstatSync(dist).isSymbolicLink() || !fs.existsSync(marker))) {
    throw new Error('Folder tujuan sudah ada dan bukan milik aplikasi.');
  }
  fs.mkdirSync(dist,{recursive:true});
  fs.writeFileSync(marker,pkg.name+' '+pkg.version);
  const exe=path.join(dist,'Super Terminal.exe');
  for(const entry of fs.readdirSync(electron)) {
    if (entry==='resources')continue;
    fs.cpSync(path.join(electron,entry),entry==='electron.exe'?exe:path.join(dist,entry),{recursive:true});
  }
  copy('app');
  fs.writeFileSync(path.join(target,'package.json'),JSON.stringify({
    name:pkg.name,main:pkg.main,productName:pkg.productName,version:pkg.version,description:pkg.description
  },null,2));
  for(const lib of Object.keys(pkg.dependencies))copy('node_modules/'+lib+'/LICENSE');
  for(const asset of [
    'node-pty/package.json','node-pty/lib','node-pty/prebuilds/win32-x64',
    '@xterm/xterm/lib/xterm.js','@xterm/xterm/css/xterm.css','@xterm/addon-fit/lib/addon-fit.js',
    '@fontsource-variable/inter/files/inter-latin-wght-normal.woff2',
    '@fontsource/jetbrains-mono/files/jetbrains-mono-latin-400-normal.woff2'
  ])copy('node_modules/'+asset);
  await rcedit(exe,{'version-string':{
    ProductName:'Super Terminal',FileDescription:'Super Terminal',CompanyName:'',OriginalFilename:'Super Terminal.exe',
    InternalName:'Super Terminal',LegalCopyright:'Super Terminal • Electron contributors'
  },'file-version':pkg.version,'product-version':pkg.version,icon:path.join(target,'app','logo.ico')});
  console.log(exe);
}
run().catch(err=>{console.error(err.message);process.exitCode=1;});
