/* Painted at viewport scale only when the scene or dimensions change.
 * The transparent air layer is the only canvas animated during play. */
(() => {
  'use strict';
  const land=document.getElementById('land'),air=document.getElementById('air');
  const ctx=land.getContext('2d',{alpha:false}),fx=air.getContext('2d');
  if(!ctx||!fx){globalThis.SanGuoScene={render(){}};return;}
  const hues=[
    ['#07222d','#386465','#efa66b','#ffdc91','#102c31','#e95925'],
    ['#1e1623','#8f4341','#f5984e','#ffe5a7','#321f26','#e95529'],
    ['#07192e','#235272','#8ba3a9','#d5f4ef','#091e36','#df6228'],
    ['#071b23','#3c726c','#a9b798','#e6e4ba','#122f31','#d56c3a'],
    ['#0f203b','#69839e','#efc7a5','#fff1d8','#132842','#f9582f']
  ];
  const H=900,full=Math.PI*2,{cos,sin,floor,abs}=Math;
  let width=0,pixel=1,a=0,quiet=false,cover=true,frame=0,last=0,X,Y,sunX,sunY,seed=1,stamp='';
  let colors=hues[0],particles=[];
  function mix(from,to,v){
    v=Math.max(0,Math.min(1,v));
    const hex=(s,i)=>parseInt(s.slice(i,i+2),16);
    return '#'+[1,3,5].map(i=>Math.round(hex(from,i)*(1-v)+hex(to,i)*v).toString(16).padStart(2,'0')).join('');
  }
  function rand(){seed=(Math.imul(seed,1664525)+1013904223)>>>0;return seed/4294967296;}
  function line(c,x,y,u,v,col,w=1){
    c.beginPath();c.moveTo(x,y);c.lineTo(u,v);c.strokeStyle=col;c.lineWidth=w;c.stroke();
  }
  function box(x,y,w,h,col){ctx.fillStyle=col;ctx.fillRect(x,y,w,h);}
  function circle(c,x,y,r,color,stroke=0){
    c.beginPath();c.arc(x,y,r,0,full);
    if(stroke){c.lineWidth=stroke;c.strokeStyle=color;c.stroke();}
    else {c.fillStyle=color;c.fill();}
  }
  function poly(points,col){
    ctx.fillStyle=col;ctx.beginPath();
    for(const [x,y] of points)ctx.lineTo(x,y);
    ctx.closePath();ctx.fill();
  }
  function wash(y,h,colors){
    const g=ctx.createLinearGradient(0,y,0,y+h);
    colors.forEach((c,i)=>g.addColorStop(i/(colors.length-1),c));
    return g;
  }
  function glow(x,y,r,base){
    const g=ctx.createRadialGradient(x,y,0,x,y,r);
    g.addColorStop(0,base+'8c');g.addColorStop(.4,base+'40');g.addColorStop(1,base+'00');
    box(x-r,y-r,2*r,2*r,g);
  }
  function pine(x,y,h,col){
    line(ctx,x,y,x+2,y-h,col,1.6);
    for(let i=1;i<6;i++){
      const w=h*(.066+.033*i),t=y-h+i*h*.128;
      poly([[x-w,t+h*.127],[x+1,t-h*.124],[x+w*.9,t+h*.102],[x,t+h*.074]],col);
    }
  }
  // Broken, ink-wash ridgelines. The hatching follows each descending face.
  function ridge(level,base,amp,shade,trees=false,foreground=false){
    const phase=level*12.78+a*6.42;
    const height=x=>{
      let m=0;
      for(let i=0;i<7;i++)m+=sin(phase+i*2.3+x*.0071*2**i)*.49**i;
      return base-amp*(.37*m+Math.min(1.35,abs(x-X)/Math.max(width*.48,270))*.81+.23);
    };
    ctx.beginPath();ctx.moveTo(-3,H);
    for(let x=-3;x<width+3;x+=2)ctx.lineTo(x,height(x));
    ctx.lineTo(width+3,H);ctx.closePath();
    ctx.fillStyle=wash(base-amp*1.4,amp*1.64,[shade,mix(shade,foreground?'#030e14':colors[2],foreground?.18:.26)]);
    ctx.fill();
    ctx.save();ctx.clip();
    for(let i=0;i<width*.81;i++){
      const x=rand()*width,t=height(x),m=rand()*amp*.37;
      line(ctx,x,t-1,x+(x<X?-1:1)*(m*.64+1),t+m,i%3===0?'#fff1cc15':'#03142013',rand()*2.4+.3);
      if(a===4&&x%7<5)line(ctx,x,t,x+5,height(x+5),'#e7f4ff91',2.85);
    }
    ctx.restore();
    if(trees)for(let i=0;i<width*.154;i++){
      const x=rand()*width;pine(x,height(x)+4,amp*(.025+rand()*.142),shade);
    }
  }
  function sky(){
    const [top,middle,low,glare]=colors;
    box(0,0,width,H,wash(0,Y,[top,middle,low]));
    const size=Math.min(101,width*(cover?.185:.16));
    sunX=X+(cover?42:28);sunY=Y-(width<720?263:304);
    glow(sunX,sunY,size*3.8,low);
    glow(sunX,sunY,size*1.84,glare);
    circle(ctx,sunX,sunY,size,wash(sunY-size,2*size,[glare,mix(low,glare,.36)]));
    circle(ctx,sunX,sunY,size*1.13,glare+'70',.94);
    circle(ctx,sunX,sunY,size*1.81,glare+'35',.9);
    for(let i=0;i<144;i++){
      const theta=full*i/144,r=size*1.79,len=i%12===0?11:i%3===0?5:2;
      line(ctx,sunX+cos(theta)*r,sunY+sin(theta)*r,sunX+cos(theta)*(r-len),sunY+sin(theta)*(r-len),glare+'56',.9);
    }
    for(let i=0;i<width*.22;i++)circle(ctx,rand()*width,rand()*Y*.49,rand()*.84+.14,glare+'85');
    for(let j=0;j<54;j++){
      const x=rand()*width,y=Y*(.09+.71*rand()),w=rand()*185+24;
      for(let k=0;k<17;k++){
        const spread=rand()*w*.52;
        const t=y+rand()*19;
        line(ctx,x-spread,t,x-spread+rand()*w,t-2,k%5===0?top+'15':glare+'16',rand()*3);
      }
    }
    for(let i=0;i<4;i++){
      ridge(i,Y-60+i*29,201-i*19,mix(low,colors[4],.26+i*.162),i===3);
      box(0,Y-137+i*33,width,137-i*33,wash(Y-137+i*33,137-i*33,[low+'00',low+'5c']));
    }
  }
  function banner(x,y,h,dir=1,col=colors[5]){
    const w=h*.5*dir;
    line(ctx,x,y,x,y-h,colors[4],h*.024+1);
    poly([[x,y-h*1.06],[x-2,y-h*.99],[x+2,y-h*.99]],'#c8a668');
    poly([[x,y-h*.96],[x+w*.5,y-h*.935],[x+w,y-h*1.03],[x+w*.73,y-h*.81],[x+w*.94,y-h*.68],[x+w*.5,y-h*.6],[x,y-h*.625]],col);
    line(ctx,x,y-h*.9,x+w*.52,y-h*.863,'#ffce786e',1.25);
    const cx=x+w*.32,cy=y-h*.774,s=h*.072;
    poly([[cx-s,cy],[cx,cy-s],[cx+s,cy],[cx,cy+s]],'#ffc66b87');
  }
  function roof(x,y,w,layers,shade=colors[4]){
    const r=w/2,h=w*.23;
    const edge=mix(colors[3],shade,.51);
    ctx.beginPath();
    ctx.moveTo(x-r,y-h*.31);ctx.quadraticCurveTo(x-r*.64,y-h*.08,x-w*.14,y-h);
    ctx.lineTo(x+w*.14,y-h);ctx.quadraticCurveTo(x+r*.64,y-h*.08,x+r,y-h*.31);
    ctx.quadraticCurveTo(x+r*.86,y+h*.1,x,y+h*.115);
    ctx.quadraticCurveTo(x-r*.89,y+h*.1,x-r,y-h*.31);
    ctx.fillStyle=shade;ctx.fill();
    ctx.strokeStyle=edge;ctx.lineWidth=Math.max(.72,w/116);ctx.stroke();
    box(x-w*.17,y-h-1,w*.34,3,shade);
    for(const sign of [-1,1]){
      line(ctx,x+sign*w*.16,y-h,x+sign*w*.186,y-h*1.13,shade,2.1);
      for(let j=1;j<8;j++){
        const k=j/8;
        line(ctx,x+sign*k*w*.14,y-h+2,x+sign*k*w*.397,y-2,'#ffffff12',.9);
      }
      if(layers){
        circle(ctx,x+sign*w*.34,y+h*.21,2.3,'#ffb55f');
        glow(x+sign*w*.34,y+h*.21,9,'#ff7930');
      }
    }
  }
  function tower(x,y,w,count,illuminated=true){
    const m=colors[4],p=w*.237;
    for(let k=0;k<count;k++){
      const span=w*(1-.115*k),base=y-k*p;
      box(x-span*.31,base-p,span*.62,p+1,m);
      box(x-span*.35,base-3,span*.70,4,m);
      for(let j=-3;j<=3;j++){
        const b=x+span*j*.079;
        box(b-span*.017,base-p*.7,span*.034,p*.384,illuminated&&rand()>.19?'#fbac5d':mix(m,colors[3],.14));
        if(illuminated&&j%3===0)glow(b,base-p*.48,span*.109,'#fa6a2e');
      }
      for(let j=-4;j<=4;j++)line(ctx,x+j*span*.073,base,x+j*span*.073,base-p,mix(m,colors[3],.123),1.58);
      roof(x,base-p*.86,span,k===0&&illuminated);
    }
    line(ctx,x,y-p*count,x,y-p*(count+1.2),m,2.8);
    if(count>2)circle(ctx,x,y-p*(count+1.2),2.6,colors[3]);
  }
  function island(x,y,w){
    const m=colors[4],r=w*.5;
    poly([[x-r,Y+8],[x-r*.77,y+14],[x-r*.43,y-4],[x+r*.35,y-7],[x+r*.83,y+16],[x+r,Y+8]],m);
    for(let j=0;j<100;j++){
      const xp=x+(rand()-.5)*w*.77;
      line(ctx,xp,y+rand()*20,xp+(rand()-.5)*37,Y,mix(m,colors[3],rand()*.095),2+rand()*9);
    }
  }
  function fortress(){
    const w=Math.max(410,Math.min(790,width*.55)),m=colors[4];
    island(X,Y-52,w);
    const raised=Y-68;
    for(let i=-8;i<=8;i++){
      const x=X+i*w*.044,y=raised+abs(i)*2.5;
      if(abs(i)>2)tower(x,y,rand()*37+53,1,false);
    }
    tower(X,raised-6,Math.min(173,w*.311),4);
    for(const i of [-1,1]){
      tower(X+i*w*.24,raised+12,w*.177,2);
      for(let j=0;j<4;j++)banner(X+i*(.13+j*.062)*w,raised+13,47+rand()*31,1,mix(m,colors[5],.73));
    }
    box(X-w*.38,raised+12,w*.76,42,m);
    for(let j=-19;j<20;j++)box(X+j*w*.0195,raised+6,w*.012,9,m);
    circle(ctx,X,raised+37,13,colors[2]);
    box(X-13,raised+37,26,18,colors[2]);
    glow(X,raised+43,43,'#ffa044');
    for(let j=-7;j<=7;j++)if(j!==0)circle(ctx,X+j*w*.046,raised+23,1.9,'#ffc763');
  }
  function camp(){
    island(X,Y-32,width);
    for(let k=0;k<14;k++){
      const x=X+(k-6.5)*50,y=Y-57+rand()*23,w=rand()*42+42;
      poly([[x-w,y],[x,y-w*.75],[x+w,y]],colors[4]);
      poly([[x-8,y],[x,y-w*.6],[x+8,y]],'#d97746');
      banner(x,y-w*.72,42);
    }
    for(const sign of [-1,1]){
      const x=X+sign*134,y=Y-79;
      for(let j=0;j<4;j++){
        line(ctx,x-27,y-j*29,x+27,y-(j+1)*29,colors[4],4);
        line(ctx,x+27,y-j*29,x-27,y-(j+1)*29,colors[4],4);
      }
      for(const s of [-1,1])line(ctx,x+s*25,y+9,x+s*25,y-124,colors[4],6);
      tower(x,y-111,112,1);banner(x+3,y-164,81);
    }
    tower(X,Y-43,119,1);
  }
  function ship(x,y,w){
    const m=colors[4];
    poly([[x-w*.55,y-37],[x-w*.42,y-25],[x+w*.45,y-25],[x+w*.56,y-42],[x+w*.41,y],[x-w*.43,y]],m);
    line(ctx,x-w*.46,y-20,x+w*.47,y-20,'#ffae58',1);
    for(let j=-4;j<=4;j++)circle(ctx,x+j*w*.09,y-14,1.7,colors[2]);
    for(let i=-1;i<=1;i++){
      const cx=x+i*w*.275,h=w*(i===0?.77:.565);
      line(ctx,cx,y-24,cx,y-h-40,m,3);
      line(ctx,cx,y-h-36,x+w*.49,y-29,m,1);
      banner(cx,y-h-13,42);
      poly([[cx-w*.112,y-h-15],[cx+w*.092,y-h-25],[cx+w*.14,y-55],[cx-w*.11,y-44],[cx-w*.134,y-h*.46]],mix(m,colors[2],.24));
      for(let j=0;j<8;j++){
        const u=y-h-15+(h-29)*j/7;
        line(ctx,cx-w*.12,u,cx+w*.125,u-9,m,1.8);
      }
      if(i!==0)tower(cx,y-25,w*.246,1);
    }
  }
  function viaduct(){
    const m=colors[4];
    for(const s of [-1,1]){
      island(X+s*226,Y-52,215);
      tower(X+s*194,Y-69,114,2);
    }
    for(const [offset,b,col] of [[0,20,m],[-24,5,m],[-35,1.1,'#ffdaad']]){
      ctx.beginPath();ctx.moveTo(X-211,Y-44+offset);
      ctx.quadraticCurveTo(X,Y-230+offset,X+211,Y-44+offset);
      ctx.strokeStyle=col;ctx.lineWidth=b;ctx.stroke();
    }
    for(let u=-198;u<=198;u+=15){
      const y=Y-135+u*u*.00206;
      line(ctx,X+u,y,X+u,y-35,m,2);
      if(u%3===0)circle(ctx,X+u,y-35,2,'#ffd48a');
    }
    tower(X,Y-137,107,1);
  }
  function cliffs(){
    island(X,Y-133,528);
    tower(X-9,Y-138,139,3);
    for(let j=0;j<48;j++){
      const s=(j%2===0?-1:1),u=66+rand()*177;
      pine(X+s*u,Y-144+u*.47,rand()*57+15,colors[4]);
    }
    for(let j=0;j<=4;j++){
      const x=X+(j%2===0?-1:1)*59,t=Y-127+j*23;
      line(ctx,x,t,X*2-x,t+21,colors[2],3);banner(x,t,25);
    }
  }
  function paint(){
    seed=110+a*129;
    sky();
    if(a===0)fortress();
    if(a===1)camp();
    if(a===2){ship(X-222,Y-19,142);ship(X+200,Y-6,199);ship(X,Y,263);}
    if(a===3)viaduct();
    if(a===4)cliffs();
    const reverse=document.createElement('canvas');
    reverse.width=land.width;reverse.height=Math.ceil(Y*pixel);
    const rc=reverse.getContext('2d');rc.drawImage(land,0,0);
    const [,,low,glare,m]=colors;
    box(0,Y,width,H-Y,low);
    for(let j=0;j<H-Y;j+=3){
      const u=(rand()-.5)*(5+j*.1);
      ctx.drawImage(reverse,0,Math.max(0,(Y-j*1.38-4)*pixel),reverse.width,4*pixel,u,Y+j,width,4);
    }
    reverse.width=reverse.height=1;
    box(0,Y,width,H-Y,wash(Y,H-Y,[m+'63',m+'d6',m]));
    for(let k=0;k<width*1.53;k++){
      const x=rand()*width,r=rand()**2*(H-Y),w=rand()*(r*.13+9);
      line(ctx,x,Y+r,x+w,Y+r,abs(x-sunX)<r*.46+19?glare+'44':(k%4===0?low+'1f':m+'60'),rand()*1.7);
    }
    ridge(8,890,164,m,true,true);
    ridge(9,966,179,'#07181e',true,true);
    for(let i=0;i<42;i++){
      const x=(i%2===0?0:width)+(i%2===0?1:-1)*rand()*width*.222;
      banner(x,835+rand()*97,148+rand()*141,1,i%3===0?'#7f2b1c':'#08171b');
    }
    // Small flecks mimic pigment against the silk rather than digital banding.
    for(let j=0;j<width*13;j++)box(rand()*width,rand()*H,1.16,1.16,j%2?'#fff2c20b':'#00000014');
    particles=Array.from({length:a===3?130:64},()=>[rand()*width,rand()*H,.31+rand(),rand()*full]);
  }
  function airAt(t){
    fx.clearRect(0,0,width,H);
    for(const [x,y,s,p] of particles){
      const fall=a>=3;
      const u=(x+width*5+sin(t*.59+p)*17+(a===3?-76:14)*s*t)%width;
      const v=((y+t*s*(a===3?360:fall?30:-22))%H+H)%H;
      if(a===3)line(fx,u,v,u-3,v+15,'#c8eadf56',s);
      else if(fall||v>Y*.5){
        fx.globalAlpha=.48+.42*sin(p+t*2);
        circle(fx,u,v,s*(fall?1.6:1.22),fall?'#fffef5':'#ffcd73');
      }
    }
    fx.globalAlpha=1;
    for(let k=0;k<28;k++){
      const x=X+sin(k*9.911)*94+sin(k+t)*16;
      const y=Y+4+((k*23+t*11)%108);
      line(fx,x,y,x+22+cos(k+t)*9,y,'#ffdfa042',1.25);
    }
    for(let i=0;i<8;i++){
      const x=(X-width*.29+width+i*13+t*15)%width,y=sunY-27-abs(i-3)*9+sin(i+t*.51)*9;
      const dy=sin(t*(3.7+i*.07)+i)*2.7-1,w=4+i*.42;
      fx.beginPath();fx.moveTo(x-w,y+dy);fx.quadraticCurveTo(x-w*.25,y-1,x,y+1.5);
      fx.quadraticCurveTo(x+w*.28,y-1,x+w,y+dy);fx.strokeStyle=colors[4];fx.lineWidth=1.55;fx.stroke();
    }
  }
  function animate(now){
    if(quiet||document.hidden){frame=0;return;}
    if(now-last>40){last=now;airAt(now*.001);}
    frame=requestAnimationFrame(animate);
  }
  function render(act=0,isCover=false,reduced=false){
    a=Math.min(4,Math.max(0,act));cover=isCover;quiet=reduced;colors=hues[a];
    const w=innerWidth,h=Math.max(innerHeight,1);
    width=w*H/h;pixel=Math.min(1.85,Math.min(2,devicePixelRatio)*h/H,2400/width);
    const mark=[w,h,a,cover,pixel].join('/');
    if(mark!==stamp){
      stamp=mark;X=width*(width<760?.51:cover?.712:.575);Y=width<760?579:612;
      for(const c of [land,air]){
        c.width=Math.round(width*pixel);c.height=Math.round(H*pixel);
        c.getContext('2d').setTransform(pixel,0,0,pixel,0,0);
      }
      paint();airAt(0);
    }
    if(!frame&&!quiet&&!document.hidden)frame=requestAnimationFrame(animate);
    else if(quiet)airAt(0);
  }
  let idle;
  addEventListener('resize',()=>{clearTimeout(idle);idle=setTimeout(()=>render(a,cover,quiet),130);});
  document.addEventListener('visibilitychange',()=>render(a,cover,quiet));
  globalThis.SanGuoScene=Object.freeze({render});
})();
