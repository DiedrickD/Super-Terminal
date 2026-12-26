'use strict';
// ASCII black hole. Light paths are traced once per size, so a frame is only a table lookup.
// Every open terminal is a star in orbit: fast while its agent works, amber when it needs the user.
const space=(()=>{
  const CW=5,CH=9,RAMPS=[' .·:-=+*x%#@',' .·;~<>*{%$@'],SHADES=56,SETS=RAMPS.length,TURN=512,RINGS=64,INNER=2.6,OUTER=8.6;
  const canvas=document.createElement('canvas'),ctx=canvas.getContext('2d',{alpha:false,willReadFrequently:true});
  canvas.className='space';
  canvas.setAttribute('role','img');
  canvas.setAttribute('aria-label','Animasi lubang hitam. Klik untuk supernova.');
  canvas.title='Setiap bintang yang mengorbit adalah satu terminal. Klik untuk supernova.';
  const maps=new Map();
  let map,atlas,image,pixels,cw,ch,wide,tall,ratio=0,touched=0,last=0,settled=0,shown,level,stars=[],timer=0,host,born=0,still=false,texture;

  function noise() {
    let seed=7;
    const rnd=()=>(seed=seed*16807%2147483647)/2147483647;
    const out=new Float32Array(TURN*RINGS);
    // Long arcs along the orbit with finer grain on top. Every layer wraps around.
    for(const [a,r,gain] of [[7,9,.5],[17,22,.3],[41,46,.2]]) {
      const grid=Float32Array.from({length:a*(r+1)},rnd);
      for(let j=0;j<RINGS;j++)for(let i=0;i<TURN;i++) {
        const x=i/TURN*a,y=j/RINGS*r,xi=x|0,yi=y|0,s=(x-xi)**2*(3-2*(x-xi)),t=(y-yi)**2*(3-2*(y-yi));
        const at=(p,q)=>grid[q*a+p%a];
        out[j*TURN+i]+=gain*((at(xi,yi)*(1-s)+at(xi+1,yi)*s)*(1-t)+(at(xi,yi+1)*(1-s)+at(xi+1,yi+1)*s)*t);
      }
    }
    return out.map(v=>Math.max(0,(v-.28)*2.1)**1.6);
  }
  /** Follow one ray backwards through curved space (Schwarzschild radius 1) and list where it meets the disk. */
  function trace(sx,sy,hits,cell) {
    const dist=24,tilt=.13,roll=-.24,scale=9.9/dist;
    const c=Math.cos(roll),s=Math.sin(roll),u=(sx*c-sy*s)*scale,v=(sx*s+sy*c)*scale;
    const ct=Math.cos(tilt),st=Math.sin(tilt),n=Math.hypot(1,u,v);
    // Rays that pass well above or below the disk cannot meet it.
    if(Math.abs(v)*dist>5.6)return [99,0];
    let x=0,y=dist*st,z=dist*ct;
    let dx=u/n,dy=(-st+v*ct)/n,dz=(-ct-v*st)/n;
    const hx=y*dz-z*dy,hy=z*dx-x*dz,hz=x*dy-y*dx,h2=hx*hx+hy*hy+hz*hz;
    let found=0,near=99;
    for(let i=0;i<420;i++) {
      const r=Math.hypot(x,y,z);
      near=Math.min(near,r);
      if(r<1.01)break;
      if(r>dist+2)break;
      const dt=Math.max(.025,(r-1)*.075),k=-1.5*h2/r**5;
      dx+=k*x*dt;dy+=k*y*dt;dz+=k*z*dt;
      const nx=x+dx*dt,ny=y+dy*dt,nz=z+dz*dt;
      if(ny*y<0) {
        const f=y/(y-ny),px=x+(nx-x)*f,pz=z+(nz-z)*f,ring=Math.hypot(px,pz);
        // Light that circles the hole is thinner than a character. It is drawn as a ring instead.
        if(ring>INNER&&ring<OUTER&&near>1.62) {
          // Matter moving towards the viewer is brighter, which makes one side glow.
          const speed=Math.sqrt(.5/(ring-1)),len=Math.hypot(dx,dy,dz);
          const toward=-(-pz*dx+px*dz)/(ring*len)*speed;
          const shift=Math.sqrt(1-1.5/ring)/(1-toward);
          const edge=Math.min(1,(ring-INNER)*2.2)*Math.min(1,(OUTER-ring)/2.4);
          hits.push([cell,ring,Math.atan2(pz,px),(INNER/ring)**1.25*edge*shift**1.5*(found?.8:1)]);
          found++;
        }
      }
      x=nx;y=ny;z=nz;
    }
    const b=Math.sqrt(h2);
    return [near,Math.exp(-(((b-2.72)/.17)**2))*(.75+.5*Math.max(-1,Math.min(1,u*dist/2.7)))];
  }
  function build(cols,rows) {
    const key=cols+'x'+rows;
    if(maps.has(key))return maps.get(key);
    const size=cols*rows,hits=[],half=Math.min(cols*wide,rows*tall*1.15)/2;
    const far=new Float32Array(size),angle=new Float32Array(size),dust=new Float32Array(size),set=new Uint16Array(size),halo=new Float32Array(size);
    for(let j=0;j<rows;j++)for(let i=0;i<cols;i++) {
      const cell=j*cols+i,x=((i+.5-cols/2)*wide)/half,y=((rows/2-j-.5)*tall)/half;
      far[cell]=Math.hypot(x,y);
      angle[cell]=Math.atan2(y,x);
      // Two samples per character, because characters are taller than wide.
      const q=tall/half/4;
      const one=trace(x,y+q,hits,cell),two=trace(x,y-q,hits,cell),near=Math.min(one[0],two[0]);
      halo[cell]=(one[1]+two[1])/2;
      // Neighbouring cells use different characters, so the disk looks like code being pulled in.
      set[cell]=(i*7+j*3)%5<2?SHADES:0;
      const spark=Math.sin(i*127.1+j*311.7)*43758.5453;
      if(near>4&&spark-Math.floor(spark)>.988)dust[cell]=.035+(spark*7-Math.floor(spark*7))*.09;
    }
    const count=hits.length,made={cols,rows,size,far,angle,dust,set,halo,light:new Float32Array(size),warm:new Float32Array(size),seen:new Float32Array(size),
      ring:new Float32Array(count),phi:new Float32Array(count),
      cell:new Uint16Array(count),row:new Uint16Array(count),turn:new Float32Array(count),spin:new Float32Array(count),gain:new Float32Array(count)};
    hits.forEach(([cell,ring,phi,gain],n)=>{
      made.cell[n]=cell;
      made.ring[n]=ring;
      made.phi[n]=phi/(2*Math.PI)+1;
      made.row[n]=Math.min(RINGS-1,(ring-INNER)/(OUTER-INNER)*RINGS|0)*TURN;
      made.turn[n]=(phi/(2*Math.PI)+1)*TURN;
      made.spin[n]=.16*(INNER/ring)**1.5*TURN;
      made.gain[n]=gain*.8;
    });
    if(maps.size>3)maps.delete(maps.keys().next().value);
    maps.set(key,made);
    return made;
  }
  function glyphs() {
    ratio=devicePixelRatio;
    cw=Math.round(CW*ratio);
    ch=Math.round(CH*ratio);
    // The real size of a character in page pixels, so the picture stays centred at any display scale.
    wide=cw/ratio;
    tall=ch/ratio;
    maps.clear();
    map=null;
    const sheet=document.createElement('canvas');
    sheet.width=cw*SHADES*SETS*2;
    sheet.height=ch;
    const g=sheet.getContext('2d',{willReadFrequently:true});
    g.fillStyle=getComputedStyle(document.documentElement).getPropertyValue('--ground').trim();
    g.fillRect(0,0,sheet.width,ch);
    g.font='700 '+8.6*ratio+'px Consolas,monospace';
    g.textAlign='center';g.textBaseline='middle';
    for(let tint=0;tint<2;tint++)for(let k=0;k<SETS;k++)for(let n=1;n<SHADES;n++) {
      const v=n/(SHADES-1),tone=Math.round(44+211*v**.8),low=v<.5?(44+211*v**.8)*.8:tone*.76;
      g.fillStyle=tint?'rgb('+tone+','+Math.round(low)+','+Math.round(tone*.45)+')':'rgb('+tone+','+tone+','+tone+')';
      g.fillText(RAMPS[k][Math.max(1,Math.round(v*(RAMPS[k].length-1)))],((tint*SETS+k)*SHADES+n+.5)*cw,ch/2);
    }
    atlas=new Uint32Array(g.getImageData(0,0,sheet.width,ch).data.buffer);
  }
  function layout() {
    if(ratio!==devicePixelRatio)glyphs();
    const cols=Math.min(130,host.clientWidth/wide|0),rows=Math.min(96,host.clientHeight/tall|0);
    if(cols<12||rows<8)return false;
    if(map&&(map.cols===cols&&map.rows===rows||performance.now()<settled))return true;
    texture??=noise();
    map=build(cols,rows);
    canvas.width=cw*cols;
    canvas.height=ch*rows;
    image=ctx.createImageData(canvas.width,canvas.height);
    pixels=new Uint32Array(image.data.buffer);
    pixels.fill(atlas[0]);
    ctx.putImageData(image,0,0);
    canvas.style.width=canvas.width/ratio+'px';
    canvas.style.height=canvas.height/ratio+'px';
    shown=new Uint16Array(map.size);
    level=new Float32Array(map.size); // Starts dark and fades in.
    return true;
  }
  const ease=v=>{v=Math.max(0,Math.min(1,v));return v*v*(3-2*v);};
  function draw(now) {
    const m=map,{light,warm,seen}=m,t=now/1000,age=(now-born)/1000;
    // The disk is swallowed from its rim inwards, bursts, and grows back from the centre.
    const reach=age<.75?1.9*(1-ease(age/.75)):2.1*ease((age-1.5)/2.6);
    light.set(m.dust);
    warm.fill(0);
    if(reach>0) {
      for(let i=0;i<m.size;i++) {
        seen[i]=reach>=1.9?1:ease((reach-m.far[i])/.45);
        light[i]+=m.halo[i]*seen[i];
      }
      // Two offset copies fade into each other, so the disk never winds up into thin lines.
      const span=16,a=t/span%1,b=(a+.5)%1,wa=ease(1-Math.abs(2*a-1)),wb=1-wa,ta=(a-.5)*span,tb=(b-.5)*span+171/40;
      const mask=TURN-1;
      for(let n=0;n<m.cell.length;n++) {
        const row=m.row[n],p=m.turn[n]+TURN*4-m.spin[n]*ta,q=m.turn[n]+TURN*4-m.spin[n]*tb,pi=p|0,qi=q|0,pf=p-pi,qf=q-qi;
        const v=(texture[row+(pi&mask)]*(1-pf)+texture[row+(pi+1&mask)]*pf)*wa+(texture[row+(qi&mask)]*(1-qf)+texture[row+(qi+1&mask)]*qf)*wb;
        light[m.cell[n]]+=m.gain[n]*(.2+v*1.3)*seen[m.cell[n]];
      }
      // One star for each terminal, with a tail along its orbit.
      for(const [k,kind] of stars.entries()) {
        const ring=3.3+(k*1.37)%4.4,pace=kind==='run'?.13:kind==='need'?.05:.028,at=(k*.382+t*pace*(4.5/ring))%1;
        const tail=kind==='run'?.2:.07,power=kind==='run'?1.5:kind==='need'?1.5+.5*Math.sin(t*3):.8;
        for(let n=0;n<m.cell.length;n++) {
          const off=(m.ring[n]-ring)/.34;
          if(off>2||off<-2)continue;
          // Distance behind the head, or a short glow in front of it.
          let d=(at-m.phi[n]+3)%1;
          if(d>.5)d=(1-d)*7;
          if(d>tail)continue;
          const v=power*Math.exp(-off*off)*(1-d/tail)**2*seen[m.cell[n]];
          light[m.cell[n]]+=v;
          if(kind==='need')warm[m.cell[n]]+=v;
        }
      }
    }
    if(age<4.4) {
      const e=Math.max(0,age-.7),core=age<.7?ease(age/.7)**3*2.4:2.4*Math.exp(-e*2.6),size=age<.7?.05+age*.07:.1+e*1.1;
      const radius=1.75*(1-Math.exp(-e*1.15)),fade=ease(1-e/3.6)*Math.min(1,e*6);
      for(let i=0;i<m.size;i++) {
        const d=m.far[i];
        let v=core>0?core*Math.exp(-((d/size)**2)):0;
        if(e>0&&fade>0) {
          const p=(m.angle[i]/(2*Math.PI)+1)*TURN;
          const grain=texture[(p&(TURN-1))+(Math.min(RINGS-1,d*26|0)*TURN)],lump=texture[((p*3|0)&(TURN-1))+20*TURN];
          const edge=radius*(.86+lump*.2),near=(d-edge)/(.05+radius*.12);
          v+=fade*(Math.exp(-near*near)*(.35+grain*1.5)+(d<edge?grain*.4*(d/edge)**2:0));
        }
        light[i]+=v;
      }
    }
    const width=canvas.width,sheet=cw*SHADES*SETS*2;
    // Characters brighten and fade instead of blinking.
    const blend=last?1-Math.exp((last-now)/(age<4.4?55:110)):1;
    last=now;
    let top=m.rows,bottom=-1;
    for(let i=0;i<m.size;i++) {
      const goal=1-Math.exp(-light[i]*1.7),v=level[i]+=(goal-level[i])*blend,step=v*(SHADES-1);
      let n=v<.04?0:Math.min(SHADES-1,Math.round(step));
      const old=shown[i]%SHADES;
      // A value between two shades keeps the current one, which stops flicker.
      if(old&&n&&Math.abs(step-old)<.8)n=old;
      if(n)n+=m.set[i]+(warm[i]>light[i]*.35?SHADES*SETS:0);
      if(n===shown[i])continue;
      shown[i]=n;
      const row=i/m.cols|0;
      if(row<top)top=row;
      bottom=row;
      let to=row*ch*width+(i-row*m.cols)*cw,from=n*cw;
      for(let y=0;y<ch;y++,to+=width,from+=sheet)for(let x=0;x<cw;x++)pixels[to+x]=atlas[from+x];
    }
    if(bottom>=top)ctx.putImageData(image,0,0,0,top*ch,width,(bottom-top+1)*ch);
    return age;
  }
  const calm=matchMedia('(prefers-reduced-motion:reduce)');
  const moving=()=>!still&&!calm.matches;
  function tick() {
    timer=0;
    if(!canvas.isConnected||!host.clientWidth||!layout())return;
    const now=performance.now(),age=draw(moving()?now:1e7);
    // Rest when another window is in front or nobody has touched anything for a while.
    if(moving()&&!document.hidden&&document.hasFocus()&&(now-touched<90000||age<5))
      timer=setTimeout(()=>requestAnimationFrame(tick),age<5?8:26);
    else last=0;
  }
  function wake() {if(!timer&&host)timer=setTimeout(tick,0);}
  function nova() {
    if(!moving())return;
    born=touched=performance.now();
    wake();
  }
  const touch=()=>{const slept=performance.now()-touched>90000;touched=performance.now();if(slept)wake();};
  for(const name of ['pointermove','pointerdown','keydown'])document.addEventListener(name,touch,{passive:true,capture:true});
  canvas.onclick=nova;
  window.addEventListener('focus',()=>{touched=performance.now();wake();});
  document.addEventListener('visibilitychange',wake);
  // Tracing a new size takes a moment, so wait until the window edge stops moving.
  const sizes=new ResizeObserver(()=>{settled=performance.now()+150;wake();clearTimeout(resizing);resizing=setTimeout(wake,170);});
  let resizing=0;
  return {
    nova,
    /** Kinds of the open terminals, in order. */
    set stars(list) {stars=list.slice(0,8).map(k=>k==='block'?'need':k);},
    show(node) {
      if(host===node&&canvas.isConnected)return;
      if(host)sizes.unobserve(host);
      host=node;
      host.append(canvas);
      sizes.observe(host);
      wake();
    },
    set still(value) {if(still!==value){still=value;born=still?0:born;wake();}},
    get running() {return timer>0;}
  };
})();
