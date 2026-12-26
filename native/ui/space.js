'use strict';
// ASCII black hole, traced and drawn by the GPU from a worker, so the page itself never waits for it.
// Every open terminal is a star in orbit: fast while its agent works, amber when it needs the user.
const space=(()=>{
  const CW=5,CH=9;
  /** Runs in the worker. It may only use its own names, because only its source text is sent there. */
  function engine() {
    const RAMPS=[' .·:-=+*x%#@',' .·;~<>*{%$@'],SHADES=56,SETS=RAMPS.length,TURN=512,RINGS=64,HITS=4;
    let canvas,gl,trace,frame,paint,noise,atlas,maps=[],states=[],size,look,stars=[],timer=0,next=0,born=0,last=0,touched=0,flip=0,told=false;
    const shared=`#version 300 es
precision highp float;precision highp int;precision highp sampler2D;
const float PI=3.14159265359,INNER=2.6,OUTER=8.6;
uniform ivec2 cells;uniform vec2 cell;
vec2 place() {return (gl_FragCoord.xy-vec2(cells)*.5)*cell/(min(float(cells.x)*cell.x,float(cells.y)*cell.y*1.15)*.5);}
float ease(float v) {v=clamp(v,0.,1.);return v*v*(3.-2.*v);}
`;
    // One ray backwards through curved space (Schwarzschild radius 1). A ray stays in one plane, where w=1/r
    // follows w''=1.5w²-w over the angle. The angles at which that plane meets the disk are known exactly.
    const TRACE=shared+`
layout(location=0) out vec4 a0;layout(location=1) out vec4 a1;layout(location=2) out vec4 b0;layout(location=3) out vec4 b1;layout(location=4) out vec4 rest;
float bend(float w) {return w*(1.5*w-1.);}
vec2 path(vec2 s,out vec4 one,out vec4 two) {
  const float dist=24.,tilt=.13,roll=-.24,scale=9.9/24.;
  one=two=vec4(0);
  float u=(s.x*cos(roll)-s.y*sin(roll))*scale,v=(s.x*sin(roll)+s.y*cos(roll))*scale,ct=cos(tilt),st=sin(tilt);
  vec3 out1=vec3(0,st,ct),dir=normalize(vec3(u,v*ct-st,-ct-v*st));
  float b=dist*length(cross(out1,dir));
  vec2 seen=vec2(b,exp(-pow((b-2.72)/.17,2.))*(.75+.5*clamp(u*dist/2.7,-1.,1.)));
  vec3 out2=normalize(dir-out1*dot(dir,out1));
  float w=1./dist,dw=-dot(dir,out1)/b,to=atan(-out1.y,out2.y),from=0.,most=0.;
  if(to<=0.)to+=PI;
  int found=0;
  for(int k=0;k<3&&found<2;k++) {
    float h=(to-from)/32.;
    for(int i=0;i<32;i++) {
      float k1=bend(w),w2=w+.5*h*dw,k2=bend(w2),w3=w2+.25*h*h*k1,k3=bend(w3),w4=w+h*dw+.5*h*h*k2,k4=bend(w4);
      w+=h*dw+h*h*(k1+k2+k3)/6.;
      dw+=h*(k1+2.*k2+2.*k3+k4)/6.;
      if(w<=0.||w>=.99)return seen;
      most=max(most,w);
    }
    // Light that circles the hole is thinner than a character. It is drawn as a ring instead.
    if(most>=1./1.62)return seen;
    vec3 r=cos(to)*out1+sin(to)*out2,go=normalize(w*(cos(to)*out2-sin(to)*out1)-dw*r);
    float ring=1./w;
    if(ring>INNER&&ring<OUTER) {
      // Matter moving towards the viewer is brighter, which makes one side glow.
      float toward=(r.z*go.x-r.x*go.z)*sqrt(.5/(ring-1.)),shift=sqrt(1.-1.5/ring)/(1.-toward);
      float edge=min(1.,(ring-INNER)*2.2)*min(1.,(OUTER-ring)/2.4);
      vec4 hit=vec4(ring,atan(r.z,r.x)/(2.*PI)+1.,pow(INNER/ring,1.25)*edge*pow(shift,1.5)*(found>0?.64:.8),0);
      if(found++==0)one=hit;else two=hit;
    }
    from=to;to+=PI;
  }
  return seen;
}
void main() {
  // Two samples per character, because characters are taller than wide.
  vec2 p=place(),q=vec2(0,cell.y/(min(float(cells.x)*cell.x,float(cells.y)*cell.y*1.15)*.5)*.25);
  vec2 up=path(p+q,a0,a1),down=path(p-q,b0,b1);
  ivec2 at=ivec2(gl_FragCoord.xy);
  uint n=uint(at.x)*1597334677u^uint(at.y)*3812015801u;
  n=(n^n>>15u)*2246822519u;n=(n^n>>13u)*3266489917u;n^=n>>16u;
  float spark=float(n&65535u)/65536.,power=float(n>>16u)/65536.;
  // Neighbouring cells use different characters, so the disk looks like code being pulled in.
  rest=vec4((up.y+down.y)*.5,min(up.x,down.x)>4.62&&spark>.988?.035+power*.09:0.,(at.x*7+(cells.y-1-at.y)*3)%5<2?1.:0.,0);
}`;
    const FRAME=shared+`
uniform sampler2D hits[4];uniform sampler2D rest,noise,old;
uniform vec4 orbit;uniform float reach,age,blend;uniform vec4 stars[8];uniform int count;
out vec4 state;
float grain(int row,float p) {
  int i=int(floor(p));
  return mix(texelFetch(noise,ivec2(i&511,row),0).r,texelFetch(noise,ivec2(i+1&511,row),0).r,p-floor(p));
}
void main() {
  ivec2 at=ivec2(gl_FragCoord.xy);
  vec2 place=place();
  vec4 base=texelFetch(rest,at,0),past=texelFetch(old,at,0);
  float far=length(place),light=base.y,warm=0.,seen=reach>=1.9?1.:ease((reach-far)/.45);
  if(reach>0.) {
    light+=base.x*seen;
    vec4 hit[4]=vec4[4](texelFetch(hits[0],at,0),texelFetch(hits[1],at,0),texelFetch(hits[2],at,0),texelFetch(hits[3],at,0));
    for(int n=0;n<4;n++) {
      vec4 m=hit[n];
      if(m.z<=0.)continue;
      // Two offset copies fade into each other, so the disk never winds up into thin lines.
      float spin=.16*pow(INNER/m.x,1.5);
      int row=min(63,int((m.x-INNER)/(OUTER-INNER)*64.));
      float v=grain(row,(m.y-spin*orbit.x)*512.)*orbit.y+grain(row,(m.y-spin*orbit.z)*512.)*orbit.w;
      light+=m.z*(.2+v*1.3)*seen;
      // One star for each terminal, with a tail along its orbit.
      for(int k=0;k<count;k++) {
        float off=(m.x-stars[k].x)/.34,d=fract(stars[k].y-m.y+3.);
        if(d>.5)d=(1.-d)*7.;
        if(abs(off)>2.||d>stars[k].z)continue;
        float glow=abs(stars[k].w)*exp(-off*off)*pow(1.-d/stars[k].z,2.)*seen;
        light+=glow;
        if(stars[k].w<0.)warm+=glow;
      }
    }
  }
  if(age<4.4) {
    float e=max(0.,age-.7),core=age<.7?pow(ease(age/.7),3.)*2.4:2.4*exp(-e*2.6),size=age<.7?.05+age*.07:.1+e*1.1;
    float radius=1.75*(1.-exp(-e*1.15)),fade=ease(1.-e/3.6)*min(1.,e*6.);
    light+=core*exp(-pow(far/size,2.));
    if(e>0.&&fade>0.) {
      float p=(atan(place.y,place.x)/(2.*PI)+1.)*512.;
      float grit=texelFetch(noise,ivec2(int(p)&511,min(63,int(far*26.))),0).r,lump=texelFetch(noise,ivec2(int(p*3.)&511,20),0).r;
      float edge=radius*(.86+lump*.2),near=(far-edge)/(.05+radius*.12);
      light+=fade*(exp(-near*near)*(.35+grit*1.5)+(far<edge?grit*.4*pow(far/edge,2.):0.));
    }
  }
  // Characters brighten and fade instead of blinking.
  float v=mix(past.x,1.-exp(-light*1.7),blend),step=v*55.;
  float n=v<.04?0.:min(55.,round(step));
  // A value between two shades keeps the current one, which stops flicker.
  if(past.y>0.&&n>0.&&abs(step-past.y)<.8)n=past.y;
  state=vec4(v,n,n>0.?n+base.z*56.+(warm>light*.35?112.:0.):0.,0);
}`;
    const PAINT=`#version 300 es
precision highp float;precision highp int;precision highp sampler2D;
uniform sampler2D state,atlas;uniform ivec2 glyph;
out vec4 color;
void main() {
  ivec2 p=ivec2(gl_FragCoord.xy),at=p/glyph,in_=p-at*glyph;
  color=vec4(texelFetch(atlas,ivec2(int(texelFetch(state,at,0).z)*glyph.x+in_.x,glyph.y-1-in_.y),0).rgb,1);
}`;

    function program(source) {
      const p=gl.createProgram(),made={p,at:{}};
      for(const [kind,text] of [[gl.VERTEX_SHADER,'#version 300 es\nvoid main() {gl_Position=vec4(gl_VertexID==1?3:-1,gl_VertexID==2?3:-1,0,1);}'],[gl.FRAGMENT_SHADER,source]]) {
        const s=gl.createShader(kind);
        gl.shaderSource(s,text);
        gl.compileShader(s);
        gl.attachShader(p,s);
      }
      gl.linkProgram(p);
      return made;
    }
    function use(made) {
      gl.useProgram(made.p);
      if(!made.ready) {
        if(!gl.getProgramParameter(made.p,gl.LINK_STATUS))throw Error(gl.getProgramInfoLog(made.p)||'shader');
        const list=gl.getProgramParameter(made.p,gl.ACTIVE_UNIFORMS);
        for(let i=0;i<list;i++){const {name}=gl.getActiveUniform(made.p,i);made.at[name]=gl.getUniformLocation(made.p,name);}
        made.ready=true;
      }
      return made.at;
    }
    function texture(w,h,inner,format,type,data=null) {
      const t=gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D,t);
      gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,gl.NEAREST);
      gl.texImage2D(gl.TEXTURE_2D,0,inner,w,h,0,format,type,data);
      return t;
    }
    function target(list) {
      const f=gl.createFramebuffer();
      gl.bindFramebuffer(gl.FRAMEBUFFER,f);
      list.forEach((t,i)=>gl.framebufferTexture2D(gl.FRAMEBUFFER,gl.COLOR_ATTACHMENT0+i,gl.TEXTURE_2D,t,0));
      gl.drawBuffers(list.map((_,i)=>gl.COLOR_ATTACHMENT0+i));
      return f;
    }
    function bind(at,name,unit,t) {
      gl.activeTexture(gl.TEXTURE0+unit);
      gl.bindTexture(gl.TEXTURE_2D,t);
      gl.uniform1i(at[name],unit);
    }
    /** Long arcs along the orbit with finer grain on top. Every layer wraps around. */
    function clouds() {
      let seed=7;
      const rnd=()=>(seed=seed*16807%2147483647)/2147483647,out=new Float32Array(TURN*RINGS);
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
    function glyphs() {
      const {cw,ch,ratio,ground}=size,sheet=new OffscreenCanvas(cw*SHADES*SETS*2,ch),g=sheet.getContext('2d',{willReadFrequently:true});
      g.fillStyle=ground;
      g.fillRect(0,0,sheet.width,ch);
      g.font='700 '+8.6*ratio+'px Consolas,monospace';
      g.textAlign='center';g.textBaseline='middle';
      for(let tint=0;tint<2;tint++)for(let k=0;k<SETS;k++)for(let n=1;n<SHADES;n++) {
        const v=n/(SHADES-1),tone=Math.round(44+211*v**.8),low=v<.5?(44+211*v**.8)*.8:tone*.76;
        g.fillStyle=tint?'rgb('+tone+','+Math.round(low)+','+Math.round(tone*.45)+')':'rgb('+tone+','+tone+','+tone+')';
        g.fillText(RAMPS[k][Math.max(1,Math.round(v*(RAMPS[k].length-1)))],((tint*SETS+k)*SHADES+n+.5)*cw,ch/2);
      }
      gl.deleteTexture(atlas);
      atlas=texture(sheet.width,ch,gl.RGBA8,gl.RGBA,gl.UNSIGNED_BYTE,g.getImageData(0,0,sheet.width,ch).data);
      look=ratio+ground;
    }
    function start() {
      gl=canvas.getContext('webgl2',{alpha:false,antialias:false,depth:false,stencil:false,powerPreference:'low-power'});
      if(!gl||!gl.getExtension('EXT_color_buffer_float'))throw Error('webgl2');
      [trace,frame,paint]=[TRACE,FRAME,PAINT].map(program);
      noise=texture(TURN,RINGS,gl.R32F,gl.RED,gl.FLOAT,clouds());
      atlas=look=null;
      maps=[];states=[];
    }
    function layout() {
      const {cols,rows,cw,ch,wide,tall,ratio,ground}=size;
      if(look!==ratio+ground)glyphs();
      for(const {t,f} of [...maps,...states]){t.forEach(x=>gl.deleteTexture(x));gl.deleteFramebuffer(f);}
      const make=n=>{const t=Array.from({length:n},()=>texture(cols,rows,gl.RGBA32F,gl.RGBA,gl.FLOAT));return {t,f:target(t)};};
      maps=[make(HITS+1)];
      canvas.width=cw*cols;
      canvas.height=ch*rows;
      gl.viewport(0,0,cols,rows);
      const at=use(trace);
      gl.uniform2i(at.cells,cols,rows);
      gl.uniform2f(at.cell,wide,tall);
      gl.bindFramebuffer(gl.FRAMEBUFFER,maps[0].f);
      gl.drawArrays(gl.TRIANGLES,0,3);
      states=[make(1),make(1)]; // Starts dark and fades in.
      size.done=true;
      last=0;
    }
    const ease=v=>{v=Math.max(0,Math.min(1,v));return v*v*(3-2*v);};
    function draw(now) {
      const {cols,rows,cw,ch,wide,tall}=size,t=now/1000,age=(now-born)/1000,from=states[flip],to=states[flip^=1];
      let at=use(frame);
      gl.bindFramebuffer(gl.FRAMEBUFFER,to.f);
      gl.viewport(0,0,cols,rows);
      gl.uniform2i(at.cells,cols,rows);
      gl.uniform2f(at.cell,wide,tall);
      maps[0].t.forEach((x,i)=>i<HITS?(gl.activeTexture(gl.TEXTURE0+i),gl.bindTexture(gl.TEXTURE_2D,x)):bind(at,'rest',i,x));
      gl.uniform1iv(at['hits[0]'],[0,1,2,3]);
      bind(at,'noise',5,noise);
      bind(at,'old',6,from.t[0]);
      const span=16,a=t/span%1,b=(a+.5)%1,wa=ease(1-Math.abs(2*a-1));
      gl.uniform4f(at.orbit,(a-.5)*span,wa,(b-.5)*span+171/40,1-wa);
      // The disk is swallowed from its rim inwards, bursts, and grows back from the centre.
      gl.uniform1f(at.reach,age<.75?1.9*(1-ease(age/.75)):2.1*ease((age-1.5)/2.6));
      gl.uniform1f(at.age,age);
      gl.uniform1f(at.blend,last?1-Math.exp((last-now)/(age<4.4?55:110)):1);
      gl.uniform1i(at.count,stars.length);
      if(stars.length)gl.uniform4fv(at['stars[0]'],stars.flatMap((kind,k)=>{
        const ring=3.3+(k*1.37)%4.4,pace=kind==='run'?.13:kind==='need'?.05:.028;
        return [ring,(k*.382+t*pace*(4.5/ring))%1,kind==='run'?.2:.07,kind==='run'?1.5:kind==='need'?-1.5-.5*Math.sin(t*3):.8];
      }));
      gl.drawArrays(gl.TRIANGLES,0,3);
      at=use(paint);
      gl.bindFramebuffer(gl.FRAMEBUFFER,null);
      gl.viewport(0,0,cw*cols,ch*rows);
      bind(at,'state',0,to.t[0]);
      bind(at,'atlas',1,atlas);
      gl.uniform2i(at.glyph,cw,ch);
      gl.drawArrays(gl.TRIANGLES,0,3);
      last=now;
      return age;
    }
    function tick() {
      timer=0;
      if(!size?.on||!canvas||gl?.isContextLost())return;
      try {
        if(!gl)start();
        if(!size.done)layout();
        const now=performance.now(),age=draw(size.still?1e7:now);
        if(!told){told=true;postMessage('ready');}
        if(size.still){last=0;return;}
        // Full pace for the burst, a calm pace in use, and a slow one when the user is elsewhere.
        const rest=age<5?0:size.focus&&now-touched<90000?20:70;
        timer=setTimeout(()=>{next=requestAnimationFrame(tick);},rest);
      } catch(e) {
        canvas=null;
        postMessage(String(e));
      }
    }
    onmessage=({data:d})=>{
      const now=performance.now();
      if(d.canvas) {
        canvas=d.canvas;
        canvas.addEventListener('webglcontextlost',e=>e.preventDefault());
        canvas.addEventListener('webglcontextrestored',()=>{gl=null;if(size)size.done=false;last=0;tick();});
      }
      if(d.size) {
        const same=size&&['cols','rows','ratio','ground'].every(k=>size[k]===d.size[k]);
        if(!size?.on)last=0;
        size={...d.size,done:same&&size.done};
      }
      if(d.stars)stars=d.stars;
      // A supernova always plays to its end, however often the user clicks.
      if(d.nova&&(now-born>=4600||!size?.done))born=now;
      if(d.touch)touched=now;
      clearTimeout(timer);
      cancelAnimationFrame(next);
      tick();
    };
  }

  const canvas=document.createElement('canvas');
  canvas.className='space';
  canvas.setAttribute('role','img');
  canvas.setAttribute('aria-label','Animasi lubang hitam. Klik untuk supernova.');
  canvas.title='Setiap bintang yang mengorbit adalah satu terminal. Klik untuk supernova.';
  let host,seen=false,still=false,touched=0,resizing=0,sent='',grid={cols:0,rows:0},worker;
  const calm=matchMedia('(prefers-reduced-motion:reduce)');
  const moving=()=>!still&&!calm.matches;
  function send(message,move) {
    if(!worker) {
      const url=URL.createObjectURL(new Blob(['"use strict";('+engine+')()'],{type:'text/javascript'})),view=canvas.transferControlToOffscreen();
      worker=new Worker(url,{name:'space'});
      // Without a usable GPU the page simply stays calm.
      const off=()=>{canvas.hidden=true;};
      worker.onmessage=({data})=>{if(data==='ready')canvas.dataset.ready='1';else{canvas.dataset.error=data;off();}};
      worker.onerror=e=>{canvas.dataset.error=e.message;off();};
      worker.postMessage({canvas:view},[view]);
    }
    worker.postMessage(message,move);
  }
  function measure() {
    const ratio=devicePixelRatio,cw=Math.round(CW*ratio),ch=Math.round(CH*ratio),wide=cw/ratio,tall=ch/ratio;
    // The real size of a character in page pixels keeps the picture centred at any display scale.
    const cols=Math.min(130,host.clientWidth/wide|0),rows=Math.min(96,host.clientHeight/tall|0);
    if(cols>=12&&rows>=8) {
      grid={cols,rows,cw,ch,wide,tall,ratio,ground:getComputedStyle(document.documentElement).getPropertyValue('--ground').trim()};
      canvas.style.width=cols*wide+'px';
      canvas.style.height=rows*tall+'px';
    }
  }
  function sync() {
    if(!host)return;
    if(!grid.cols)measure();
    const size={...grid,on:seen&&!document.hidden&&grid.cols>0,still:!moving(),focus:document.hasFocus()},key=JSON.stringify(size);
    if(key===sent||!worker&&!size.on)return;
    sent=key;
    send({size});
  }
  function nova() {
    if(moving()&&worker)send({nova:true});
  }
  // The worker slows down when nobody has touched anything for a while.
  const touch=()=>{if(performance.now()-touched>30000){touched=performance.now();if(worker)send({touch:true});}};
  for(const name of ['pointermove','pointerdown','keydown'])document.addEventListener(name,touch,{passive:true,capture:true});
  canvas.onclick=nova;
  for(const name of ['focus','blur'])window.addEventListener(name,sync);
  document.addEventListener('visibilitychange',sync);
  calm.addEventListener('change',sync);
  new IntersectionObserver(list=>{seen=list.at(-1).isIntersecting;sync();}).observe(canvas);
  // A new size starts dark, so wait until the window edge stops moving.
  const sizes=new ResizeObserver(()=>{
    clearTimeout(resizing);
    if(grid.cols&&host.clientWidth)resizing=setTimeout(()=>{measure();sync();},150);
    else sync();
  });
  let list='';
  return {
    nova,
    /** Kinds of the open terminals, in order. */
    set stars(kinds) {
      const next=kinds.slice(0,8).map(k=>k==='block'?'need':k);
      if(next.join()===list)return;
      list=next.join();
      send({stars:next});
    },
    show(node) {
      if(host===node&&canvas.isConnected)return;
      if(host)sizes.unobserve(host);
      host=node;
      host.append(canvas);
      if(host.clientWidth)measure();
      sizes.observe(host);
      sync();
    },
    set still(value) {if(still!==value){still=value;sync();}}
  };
})();
