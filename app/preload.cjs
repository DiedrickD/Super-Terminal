'use strict';
const {contextBridge,ipcRenderer} = require('electron');
const api={};
for (const name of ['state','refresh','choose','edit','login','cancel','remove','folder','billing','usage','open','close']) {
  api[name]=async payload=>{
    const {value,error}=await ipcRenderer.invoke('st-'+name,payload);
    if (error) throw new Error(error);
    return value;
  };
}
for (const name of ['input','resize']) api[name]=payload=>ipcRenderer.send(name,payload);
api.listen=(name,fn)=>{
  if (['state','output','exit','notice'].includes(name)) ipcRenderer.on(name,(_event,payload)=>fn(payload));
};
api.copy=val=>{
  if(typeof val!=='string' || val.length>1048576) return;
  const cb=e=>{e.clipboardData.setData('text/plain',val);e.preventDefault();};
  document.addEventListener('copy',cb,{once:true});
  document.execCommand('copy');
  document.removeEventListener('copy',cb);
};
api.paste=()=>document.execCommand('paste');
contextBridge.exposeInMainWorld('desktop',api);
