const {Resvg}=require('@resvg/resvg-js');
const fs=require('node:fs');
const dir=require('node:path').resolve(__dirname,'..','app');
const names=['orbit','code-xml','arrow-up-right','calendar-days','check','chevron-down','circle-alert','circle-check','clock-3',
  'copy','ellipsis','external-link','folder','folder-open','history','keyboard','log-in','log-out','panel-left',
  'plus','refresh-cw','shield-alert','square-terminal','terminal','user-round','x','zoom-in','minus','arrow-right',
  'chevron-right','monitor','settings-2','rotate-cw','triangle-alert','info','circle-help','list-restart','notebook-text','maximize','minimize',  'search','arrow-left','list-todo','hard-drive'];
const dict={};
for(const name of names){
  const svg=fs.readFileSync(require.resolve('lucide-static/icons/'+name+'.svg'),'utf8');
  dict[name]=svg.slice(svg.indexOf('>',svg.indexOf('<svg'))+1,svg.lastIndexOf('</svg>')).trim().replace(/\s+/g,' ');
}
fs.writeFileSync(dir+'/icons.js','// Lucide icons, ISC license\nwindow.icons = '+JSON.stringify(dict)+';\n');
const sizes=[16,24,32,48,64,128,256];
const ico=Buffer.alloc(6+sizes.length*16);
ico.writeUInt16LE(1,2);ico.writeUInt16LE(sizes.length,4);
const svg=fs.readFileSync(dir+'/logo.svg','utf8');
let offset=ico.length;
const images=sizes.map((size,i)=>{
  const img=new Resvg(svg,{fitTo:{mode:'width',value:size}}).render().asPng();
  const base=6+i*16;
  ico[base]=ico[base+1]=size%256;
  ico.writeUInt16LE(1,base+4);ico.writeUInt16LE(32,base+6);
  ico.writeUInt32LE(img.length,base+8);ico.writeUInt32LE(offset,base+12);
  offset+=img.length;
  return img;
});
fs.writeFileSync(dir+'/logo.ico',Buffer.concat([ico,...images]));
