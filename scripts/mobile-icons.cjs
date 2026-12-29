'use strict';
const {Resvg}=require('@resvg/resvg-js');
const fs=require('node:fs');
const svg=fs.readFileSync(__dirname+'/../app/logo.svg','utf8');
fs.writeFileSync(__dirname+'/../mobile/192.png',new Resvg(svg,{fitTo:{mode:'width',value:192}}).render().asPng());
