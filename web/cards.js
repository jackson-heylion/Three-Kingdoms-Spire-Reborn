/* 三国登塔录 · 兵书百景
 * Original miniature prints. Cost and text live outside this illustration.
 * Paths remain local to the SVG; no fonts, URL references, or mutable art state.
 */
(() => {
  'use strict';
  const K='#101920', B='#253646', D='#4e606a', G='#efc576', H='#fff2c3',
    I='#efdcb0', M='#98b5b3', R='#ae2c27', F='#fa7141', P='#ffc2af',
    T='#217974', A='#74d1a3', Y='#ffe891', V='#c09cd5', U='#472448',
    O='#9d5c32', J='#163b42', W='#fff9df';
  const fade=(o)=>o===1?'':' opacity="'+o+'"';
  const p=(c,d,o=1)=>'<path fill="'+c+'" d="'+d+'"'+fade(o)+'/>';
  const s=(c,w,d,o=1)=>'<path fill="none" stroke="'+c+'" stroke-width="'+w+'" d="'+d+'"'+fade(o)+'/>';
  const dot=(c,x,y,r,o=1)=>'<circle fill="'+c+'" cx="'+x+'" cy="'+y+'" r="'+r+'"'+fade(o)+'/>';
  const ring=(x,y,r,c,w=1)=>'<circle fill="none" cx="'+x+'" cy="'+y+'" r="'+r+'" stroke="'+c+'" stroke-width="'+w+'"/>';
  const g=(t,v)=>'<g transform="'+t+'">'+v+'</g>';
  const at=(x,y,z,a,v)=>g('translate('+x+' '+y+') rotate('+a+') scale('+z+')',v);
  const flip=v=>g('translate(150 0) scale(-1 1)',v);
  const mirror=v=>v+g('scale(-1 1)',v);
  const repeat=(n,f)=>Array.from({length:n},(_,i)=>f(i)).join('');
  const jewel=(x,y,c,z=1)=>at(x,y,z,0,p(K,'M0 -10L8 0 0 10 -8 0Z')+
    p(G,'M0 -8L6 0 0 8 -6 0Z')+p(c,'M0 -5L4 0 0 5 -4 0Z')+p(W,'M0 -5L-4 0 -1 -1Z'));
  const glint=(x,y,z=1,a=0)=>at(x,y,z,a,p(W,'M0 -11L1 -2 11 0 1 1 0 11 -1 2 -11 0 -1 -1Z'));
  const light=(x,y,z=1,c=G)=>dot(c,x,y,36*z,.08)+dot(c,x,y,25*z,.16)+dot(c,x,y,19*z,.39)+dot(c,x,y,15*z,.92);
  const cloud=(x,y,z,c=H)=>at(x,y,z,0,p(c,'M-49 7H7Q15 6 10 3Q3 1 6 6Q-1 5 3 0C10 -10 24 9 34 0Q36 10 18 7H13L35 10H-26L-7 8Z',.62)+
    s(c,1,'M-35 5H0M-15 3C-8 3 -8 -7 1 -7Q10 -8 10 -4M23 -4H43',.86));
  // River and hills use broken bands of light instead of an SVG filter.
  const landscape=(x=104,c=Y)=>light(x,27,1.45,c)+ring(x,27,26,c,.6)+
    p(D,'M-2 44L20 29 26 34 55 17 84 45 99 37 108 41 139 20 153 28V84H-2Z')+
    p(M,'M0 46L20 29 15 37 26 34 55 17 49 28 60 24 84 45 48 33 23 43ZM101 45L139 20 128 36 134 35 110 47Z')+
    p(B,'M-1 37L14 41 29 36 65 52 80 46 110 50 133 38 151 45V84H-1Z')+
    p(J,'M0 56L70 51 150 55V82H0Z')+
    p(M,'M4 56L138 53 101 56 119 57 31 58 88 56ZM35 64L82 62 137 62 95 64 110 66 44 67 85 65Z',.64)+
    s(G,.8,'M36 46H75M5 62H43M108 59H145M105 70H129M85 73H115M13 72H68M58 78H95',.75)+
    s(H,1,'M12 38L29 36 53 46M35 29L55 17 64 26M127 28L139 20 146 25',.8);
  const night=()=>p('#111c2e','M0 0H150V83H0Z',.82)+light(97,28,1.25,M)+dot(I,97,28,19)+
    p(B,'M0 55L18 40 32 47 57 27 96 56 114 42 119 44 136 25 150 35V82H0Z')+
    p(K,'M0 43L26 56 44 49 83 68 100 53 127 57 150 39V82H0Z')+
    s(M,.8,'M38 42L57 27 68 35M121 42L136 25 149 35M0 65H43M105 66H144',.65)+
    glint(39,16,.4)+glint(123,10,.3)+dot(I,65,9,1)+dot(M,141,23,1)+cloud(121,45,.8,M);
  const gale=(c=F)=>p(K,'M-1 36L46 24 25 34 138 -2H151V40L96 60 112 52 0 85Z',.66)+
    p(c,'M0 74L118 18 93 34 151 8 116 28 151 18 33 71 59 54ZM5 49L77 20 59 31 17 45Z',.68)+
    p(H,'M0 60L75 30 24 54ZM26 79L149 26 83 57ZM66 19L111 1 77 17Z',.75)+
    s(c,1,'M5 40L71 15M88 68L140 45M0 68L49 47M114 15L141 3');
  const swirls=(c=A)=>dot(K,77,42,42,.52)+
    p(c,'M6 45C16 11 81 -8 114 10C86 3 34 21 29 36L47 23Q16 53 52 69Q9 55 24 31ZM143 32C142 70 83 87 37 73Q101 78 122 40L113 62Q138 42 132 20Z',.78)+
    s(H,1,'M4 54Q14 17 72 6M35 24Q73 -6 124 19M18 40Q8 62 36 69M83 78Q135 72 145 41M104 66Q142 49 129 19',.78);
  const flash=(c=F)=>dot(K,77,41,43,.52)+
    p(c,'M0 24L53 31 28 6 60 26 54 -4 76 22 96 2 92 24 138 2 108 27 152 20 107 43 140 57 97 54 110 81 81 62 61 83 64 64 8 80 43 55 0 55 47 42Z',.83)+
    p(Y,'M18 30L65 38 51 20 71 31 70 13 85 35 129 13 91 42 122 48 87 51 93 65 75 53 39 69 61 49 27 48 66 43Z')+
    light(76,43,.72,H);
  const cut=(x,y,z,a,c=H)=>at(x,y,z,a,p(c,'M-73 17Q-9 12 70 -24Q7 15 -64 21L-34 16Z')+
    p(W,'M-54 16L32 -8 61 -18Q22 4 -54 16Z')+s(c,.9,'M-41 24Q19 13 54 -8M-71 14L-35 8'));
  const sparks=(c=Y)=>p(c,'M16 56L28 50 22 55ZM38 21L43 14 44 19ZM123 58L137 51 129 58ZM122 18L127 9 127 16ZM52 78L60 69 58 75ZM98 69L105 71 96 74ZM112 39L123 32 118 38Z')+
    glint(32,37,.42)+glint(115,66,.52)+dot(c,132,31,1.5)+dot(H,21,65,1.2);
  const embers=(x=77,y=78,z=1,c=F)=>at(x,y,z,0,
    p(R,'M-70 7Q-38 4 -56 -36L-31 -19Q-50 -51 -27 -58Q-32 -46 -17 -38C-22 -66 9 -54 5 -86C33 -65 6 -45 27 -43Q24 -52 48 -65Q38 -43 49 -35Q63 -45 62 -52Q79 -18 45 7Z')+
    p(c,'M-50 5Q-29 3 -43 -19L-25 -13Q-39 -40 -30 -44Q-25 -28 -13 -26C-11 -51 11 -54 6 -75C24 -48 0 -38 25 -31Q37 -32 39 -48Q52 -29 40 -19L59 -34Q58 -2 33 5Z')+
    p(Y,'M-33 6Q-17 1 -27 -18L-12 -10Q-15 -29 3 -48Q-3 -21 14 -23L20 -35Q38 -13 26 -6L44 -15 35 6Z')+
    p(W,'M-13 5L-10 -9 -5 -5 4 -25 12 -7 17 -10 15 4Z')+
    p(c,'M-51 -48Q-66 -54 -51 -69ZM-8 -62L-12 -74 -4 -68ZM30 -57L29 -69 34 -72Z'));

  // Lacquer, bronze and folded steel. Motifs share the same catch-light.
  const blade=(x,y,z,a,c=R)=>at(x,y,z,a,
    p(K,'M-68 -6L-36 -6 -35 -15 -20 -7 43 -7 68 0 44 7 -20 7 -35 15 -36 5 -67 6Z')+
    p(M,'M-29 -5H42L65 0 42 5H-29Z')+p(H,'M-29 -5H42L64 0H-24Z')+
    p(D,'M-28 0H54L39 3H-25Z')+s(W,1.4,'M-13 -4H40L59 -1')+
    p(c,'M-64 -3H-35V3H-64Z')+s(G,1.2,'M-59 -3L-55 3M-52 -3L-48 3M-45 -3L-41 3')+
    p(G,'M-67 -4H-61V4H-67ZM-34 -12L-20 -5 -24 0 -20 5 -34 12 -31 0Z')+
    jewel(-29,0,c,.8)+s(G,.9,'M-18 -2H5L12 0 5 2H-18'));
  const tail=(c=R)=>p(c,'M-8 0Q-40 4 -35 15Q-45 22 -69 16Q-52 31 -26 19L-42 29Q-6 24 -8 0Z')+
    s(F,1.5,'M-14 4L-28 16Q-44 26 -59 20M-17 11L-27 21');
  const pole=()=>p(K,'M-89 -5H20V5H-89Z')+p(O,'M-89 -3H15V3H-89Z')+s(G,1.8,'M-89 -2H10')+
    s(I,2,'M-74 -3V3M-69 -3V3M-28 -3V3M-21 -3V3M-13 -3V3');
  const crescent=(x,y,z,a)=>at(x,y,z,a,pole()+tail(T)+
    p(K,'M-16 -8L0 -14 8 -24 15 -18Q31 -17 64 -29Q52 13 9 19L8 9 -16 9Z')+
    p(M,'M-2 -7L10 -20 14 -16Q39 -16 61 -25Q47 9 12 16L8 7Z')+
    p(H,'M8 5Q42 1 61 -25Q46 10 12 16Z')+
    p(T,'M-6 -6L9 -18 18 -11 43 -15Q25 6 0 4Z')+
    s(G,1.7,'M-5 -3L10 -16 16 -11 34 -13 25 -8 18 -8 15 -5 22 -5 15 0H8')+
    p(G,'M-14 -6L-6 -9 6 -6 15 3 6 3 11 11 -5 5 -14 6Z')+jewel(-5,0,T,1)+
    s(W,1,'M13 13Q40 6 53 -13'));
  const halberd=(x,y,z,a)=>at(x,y,z,a,pole()+tail()+
    p(K,'M-14 -9L12 -10 3 -21 0 -30Q35 -29 38 -6L66 0 38 6Q33 30 0 30L3 21 12 10 -14 9Z')+
    mirrorV(p(G,'M6 -26Q36 -24 35 -3L25 -4Q19 -15 11 -14L17 -9 -10 -3 -8 -7 9 -11Z')+
      p(H,'M6 -26Q34 -22 35 -5Q28 -18 12 -20Z')+p(R,'M17 -20Q28 -16 29 -7L24 -10Z'))+
    p(M,'M-10 0L11 -6 60 0 11 6Z')+p(H,'M-10 0L12 -6 61 0Z')+
    s(G,2.2,'M-15 -5V5M-10 -6V6')+jewel(1,0,R,1.12));
  function mirrorV(v) {return v+g('scale(1 -1)',v);}
  const arrow=(x,y,z,a,c=R)=>at(x,y,z,a,p(K,'M-70 -11L-47 -10 -37 -3 34 -3 30 -12 68 0 30 12 34 3 -37 3 -47 10 -70 11 -60 0Z')+
    p(c,'M-66 -9H-49L-39 0 -49 9H-66L-58 0Z')+s(G,1.2,'M-59 -8L-51 0 -59 8M-53 -8L-45 0 -53 8')+
    s(H,2.3,'M-62 0H48')+p(I,'M34 -9L64 0 34 9 41 0Z')+p(D,'M41 0H63L39 6Z')+p(W,'M37 -8L63 0 45 -2Z')+
    s(G,4,'M28 0H38'));
  const bow=(x,y,z,a,c=R)=>at(x,y,z,a,s(H,1.5,'M18 -39L-39 0 18 39')+
    mirrorV(p(K,'M0 3Q-4 -17 8 -23Q25 -32 14 -44Q35 -37 25 -23Q13 -14 12 3Z')+
      p(G,'M3 0Q0 -15 12 -23Q24 -31 19 -40Q29 -33 23 -25Q13 -20 9 -2Z')+
      p(c,'M5 0Q2 -14 12 -20L22 -28Q9 -13 8 0Z')+s(H,1,'M6 -18Q20 -26 21 -33'))+
    p(K,'M-1 -9H13V9H-1Z')+s(G,2,'M1 -7H12M1 7H12')+jewel(6,0,c,.69));
  const pavise=(x,y,z,a,c=T)=>at(x,y,z,a,p(K,'M0 -41L35 -26 30 10Q23 27 0 41Q-23 27 -30 10L-35 -26Z')+
    p(G,'M0 -38L32 -24 27 8Q21 26 0 38Q-21 26 -27 8L-32 -24Z')+
    p(B,'M0 -33L28 -21 23 7Q17 23 0 33Q-17 23 -23 7L-28 -21Z')+
    p(c,'M0 -32L-27 -20 -21 9 0 32Z')+
    mirror(p(G,'M2 -17L19 -23 15 -14 23 -17 18 -5 12 -1 19 -1 13 10 9 7 10 15 3 23 3 9 6 2 13 -7 5 -5Z')+
      p(K,'M6 -13L17 -17 11 -9 7 -9Z')+p(W,'M6 -13L14 -15 9 -11Z')+
      dot(H,25,-18,1.7)+dot(H,22,5,1.7)+dot(H,11,23,1.5))+
    s(H,1.4,'M-29 -23L0 -36 29 -23M0 36L-19 19')+jewel(0,-23,c,.8)+jewel(0,0,R,1.14));
  const dragon=(x,y,z,a,c=T)=>at(x,y,z,a,
    p(K,'M-66 18Q-39 26 -26 10Q-10 -4 -32 -7Q-63 -8 -47 -28C-29 -45 0 -45 19 -24L38 2Q32 29 -11 31L-4 23Q-33 42 -66 18Z')+
    p(c,'M-59 22Q-17 25 -22 1Q-24 -7 -36 -10C-58 -16 -39 -39 -8 -36Q15 -33 25 -12L33 5Q26 25 -10 29L1 18Q-29 35 -59 22Z')+
    p(A,'M-45 -17Q-47 -34 -15 -34Q-37 -30 -39 -15L-44 -13ZM-41 24Q-6 18 -11 -2Q-4 13 -26 23L-20 25Z')+
    s(G,2,'M-52 22C-15 29 2 -4 -29 -13Q-46 -27 -10 -31L7 -25M-10 28Q26 20 26 1')+
    s(H,1,'M-31 -13L-26 -22 -18 -17 -14 -27 -5 -20M-6 11L-1 17 5 10 9 14 14 8')+
    p(G,'M14 -9L-5 -8 -19 -23 0 -18 -9 -37 18 -20 8 -34 35 -23 42 -32 41 -15Z')+
    p(K,'M0 -25L27 -17 46 -24 43 -14 58 -8 66 -10 61 3 47 7 60 14 49 20 30 12 11 25 15 9 -9 13 8 -1Z')+
    p(c,'M9 -18L29 -13 43 -21 40 -11 62 -6 57 1 37 4 52 15 29 8 16 18 22 3 -2 10 14 -2Z')+
    p(H,'M5 -13L30 -7 40 -13 39 -5 24 0 17 -4ZM26 4L46 4 42 10 37 7 35 12Z')+
    p(G,'M24 -1L40 -4 56 -7 59 -4 49 -2 40 0 34 2Z')+dot(K,32,-7,2.4)+dot(Y,33,-8,1)+
    s(I,1.6,'M53 0Q75 8 55 25Q47 28 50 22M39 9Q49 35 25 33Q14 29 20 25Q26 24 24 29'));
  const tiger=(x,y,z,a,c=F)=>at(x,y,z,a,
    mirror(p(K,'M0 -28L17 -24 34 -31 33 -14 41 -5 34 0 43 16 29 13 31 25 18 22 11 34H-1V-28Z')+
      p(c,'M0 -25L15 -20 30 -27 28 -12 36 -5 27 -4 36 10 24 7 26 20 15 16 8 29H0Z')+
      p(K,'M21 -20L28 -24 26 -15ZM0 -22L14 -17 2 -16 9 -11 0 -12ZM4 -4L23 -14 30 -11 23 -8 31 -8 17 -2 6 1ZM19 3L33 7 18 8Z')+
      p(Y,'M7 -4L22 -10 16 -4 9 -2Z')+dot(K,14,-6,1.6)+
      p(I,'M0 4L14 0 24 7 15 9 20 14 10 13 8 27 0 30Z')+
      s(H,1,'M14 7L40 3M16 9L39 11M16 11L36 18'))+
    p(K,'M-10 3H10L4 9 14 12 10 24 0 28 -10 24 -14 12 -4 9Z')+
    p(R,'M-7 22Q0 16 7 22L0 26Z')+p(W,'M-12 12L-5 13 -8 21ZM12 12L5 13 8 21Z'));
  const steed=(x,y,z,a,c=R)=>at(x,y,z,a,
    p(K,'M-62 31Q-56 15 -27 4L-57 7 -31 -5 -53 -8 -24 -17 -41 -23 -8 -28 17 -26 15 -41 26 -30 42 -38 34 -21 40 -13 39 -6 58 10 52 21 40 23 10 9 1 35Z')+
    p(c,'M-40 32Q-19 16 -12 -10L10 -21 24 -24 32 -31 28 -19 35 -12 35 -5 53 10 50 18 41 19 18 7 10 6 -5 34Z')+
    p(F,'M-38 29Q-21 20 -8 -10L12 -19 -4 15 7 8 -8 29ZM25 -17L33 -12 31 -6 47 11 33 5Z')+
    p(O,'M-52 -8L-23 -16 7 -25 -15 -25 -32 -22 -19 -20ZM-44 15L-28 12 -50 23 -29 19 -16 3Z')+
    s(G,1.3,'M-40 1L-14 -8 -27 -8 7 -21M-42 8L-27 4 -9 -12M-26 25L-7 4M-42 -8L-17 -15')+
    p(K,'M11 -10L30 -10 22 -4 16 -5ZM44 10L50 8 51 13 47 14ZM23 4L37 12 49 16 39 16Z')+
    p(Y,'M16 -9L27 -9 20 -6Z')+s(G,3.6,'M0 -23L18 6 28 -21M34 17L44 3')+
    s(H,1.3,'M0 -23L18 6 28 -21M33 16L43 3M18 9Q4 26 -28 26')+jewel(17,5,c,.86));
  const rider=(x,y,z,a,c=R)=>at(x,y,z,a,
    s(K,6,'M-20 7L-32 23 -47 27M-17 12L-15 22 -26 35M14 8L28 1 47 14M11 8L23 19 13 32')+
    s(G,1.8,'M-20 7L-32 23 -47 27M-17 12L-15 22 -26 35M14 8L28 1 47 14M11 8L23 19 13 32')+
    p(K,'M-64 8Q-39 -17 -21 -7L7 -7 22 -21 34 -18 40 -26 40 -16 52 -6 46 0 31 -5 24 6Q18 21 -25 14L-30 3 -50 13 -43 6Z')+
    p(O,'M-57 6L-35 -5 -6 -3 12 -4 24 -18 36 -16 48 -7 45 -4 31 -8 20 8 3 12 -23 10 -29 -2Z')+
    s(I,1.7,'M-51 1L-34 -6 -19 -5M14 -7L24 -17 36 -15 45 -6M28 -15L34 -7M24 1L41 -11')+
    p(c,'M-10 -20Q-38 -25 -50 -13L-32 -15 -42 -9 -11 -12 -19 6 4 10 9 -2 1 -20Z')+
    s(K,5,'M-6 -19L-3 -6 7 -1 0 11M-8 -15L15 -10')+
    s(G,1.7,'M-7 -15L-3 -6 8 -1 1 12M-8 -15L15 -10M-38 -16L-27 -19 -14 -18')+
    dot(K,0,-24,7)+p(I,'M-2 -26H6L4 -20 -1 -21Z')+p(c,'M-6 -28Q-4 -37 -27 -32Q-13 -31 -8 -22Z')+
    s(G,2,'M-7 -24L0 -30 7 -26M-35 -2L49 -29')+p(H,'M42 -30L65 -35 46 -26Z'));

  // Military banners, court regalia and narrative props.
  const banner=(x,y,z,a,c=R,mark=true)=>at(x,y,z,a,
    p(K,'M-43 -27Q-21 -13 -6 -28L19 -32V10Q4 8 -11 17L-29 20 -22 11 -44 12 -35 4 -45 0 -32 -7Z')+
    p(c,'M-37 -22Q-16 -14 0 -26L16 -28V6Q4 5 -10 13L-23 17 -16 8 -36 10 -28 2 -39 0 -29 -6Z')+
    p(K,'M-30 -13L-18 -7 -22 -18 -9 -20 -10 -1 1 -25 14 -24 13 -20 11 1 -29 6 -20 0Z',.32)+
    s(G,1.5,'M-33 -19Q-12 -11 2 -23L14 -26M-30 7Q-17 9 4 3L14 4')+
    s(K,5,'M17 -38V39')+s(I,2,'M17 -37V39')+p(G,'M12 -33L17 -43 22 -33Z')+
    (mark?jewel(-3,-9,T,1.26):''));
  const ranks=(x,y,z,c=R)=>at(x,y,z,0,repeat(5,i=>{
    const dy=[5,2,0,2,5][i];
    return at((i-2)*22,dy,1,0,
      s(K,3,'M-10 20L-7 -27')+s(G,1.3,'M-10 18L-7 -25')+p(I,'M-10 -23L-6 -34 -4 -23Z')+
      p(K,'M-12 21L-11 5 -6 2 -9 -1 -7 -10 0 -16 7 -10 9 0 6 2 12 5 12 21Z')+
      p(D,'M-7 -6L0 -13 7 -6 8 -3 -8 -3ZM-9 7L-5 3 0 9 6 3 10 8 8 12 0 11 -8 13Z')+
      p(c,'M-3 -12L1 -22 4 -18 2 -10ZM-7 17L0 10 7 17 0 21Z')+
      s(G,1.4,'M-8 -3H8M0 -11V-5M-9 8L0 14 9 8')+p(I,'M-4 -1H4L1 4 -3 2Z'));
  }));
  const seal=(x,y,z,a,c=R)=>at(x,y,z,a,
    p(K,'M-34 -9L-24 -15 -20 -22 -25 -26 -13 -34 4 -32 15 -27 18 -36 26 -31 23 -18 32 -14 35 12 8 30 -31 18Z')+
    p(G,'M-30 -7L-13 -18 4 -26 -9 -31 -17 -27 -13 -24 -19 -21 -20 -26 -14 -32 6 -30 16 -21 20 -31 24 -28 18 -13 30 -12 11 3Z')+
    p(O,'M-14 -17L1 -22 6 -19 3 -10 12 -14 20 -11 9 -6 -15 -8Z')+
    p(c,'M-30 -7L8 1 31 -11 31 11 8 26 -28 15Z')+
    p(K,'M8 2L31 -12 31 10 9 25Z',.49)+s(G,2,'M-29 -5L8 3 31 -10M8 3V25M-29 13L8 24 31 9')+
    s(H,1.5,'M-23 8V0L0 5V16L-17 11V6L-6 8M14 16V6L26 -2V6L20 9M-20 -28L-14 -31 2 -29 11 -22'));
  const pouch=(x,y,z,a,c=T)=>at(x,y,z,a,p(K,'M-13 -19L-20 -34 -7 -31 -3 -39 7 -34 20 -35 13 -18Q48 16 16 29L0 35 -18 29Q-44 17 -13 -19Z')+
    p(c,'M-9 -19L-16 -31 -6 -27 -3 -34 6 -30 16 -31 9 -17Q40 15 14 26L0 31 -14 26Q-36 18 -9 -19Z')+
    p(K,'M4 -16Q35 17 2 29L17 24Q36 13 10 -16L14 -30 5 -26Z',.38)+
    s(G,1.3,'M-9 -15Q-27 6 -19 16L-7 24M10 -15Q26 10 17 18L9 24M-16 6L0 -9 15 6 0 21Z')+
    jewel(0,6,R,1.21)+s(R,4,'M-11 -18H13Q36 -25 33 -13Q30 -8 15 -18L31 17M11 -19Q17 -37 24 -29Q27 -23 13 -18')+
    s(G,1.5,'M-12 -20H13M-11 -16H11M28 11L33 9')+p(F,'M27 13L33 11 41 26 31 23Z'));
  const manuscript=(x,y,z,a)=>at(x,y,z,a,
    p(K,'M-44 -26L39 -26 44 -30 51 -28 49 24 39 28 33 24 -41 27 -51 22 -53 -25Z')+
    p(I,'M-46 -22Q-15 -27 3 -22Q15 -18 42 -24L43 20Q22 27 -5 21L-46 23Z')+
    p(G,'M-43 -22Q-24 -26 -6 -22Q-20 -14 -19 8L-12 21 -44 23Z')+
    p(M,'M-33 10L-18 -3 -10 3 3 -13 13 -4 26 -10 37 6 34 13 -33 14Z')+
    p(T,'M-31 9L-16 4 -11 7 0 -7 4 -1 11 -3 22 6 30 5 35 12 -27 14Z')+
    s(H,2,'M14 -13Q-14 -8 20 5Q28 10 -7 15L-10 21')+
    s(O,1.1,'M-36 -15H-14M-35 -11H-21M-34 -6H-28M-31 17H36M-38 -18H36')+
    mirror(p(O,'M40 -29H47V27H40Z')+s(H,1.8,'M42 -25V22M39 -20H48M39 18H48')+dot(G,43,-27,4)+dot(G,43,25,4))+
    dot(R,30,8,4)+s(G,1,'M28 7H32V10H28Z'));
  const drop=(x,y,z,c=R)=>at(x,y,z,0,p(K,'M0 -35C-5 -18 -26 -4 -23 12A24 23 0 0 0 23 8Q22 -5 0 -35Z')+
    p(c,'M0 -30C-6 -14 -23 2 -20 13A21 20 0 0 0 20 9Q18 -4 0 -30Z')+
    p(c===R?F:A,'M-1 -21Q-23 7 -14 18Q-8 25 0 21C-17 8 -3 2 -1 -21Z')+
    p(W,'M-3 -12Q-20 7 -12 11Z')+dot(H,-10,15,2)+s(H,1,'M3 24Q18 20 17 7',.76));
  const potion=(x,y,z,a,c=T)=>at(x,y,z,a,
    p(K,'M-9 -37H9L8 -30H13V-22L9 -18 11 -9Q38 8 19 27L9 34H-10Q-40 18 -10 -10L-9 -19 -13 -22V-30H-8Z')+
    p(M,'M-9 -27H10V-23L6 -20 8 -7Q38 16 8 30H-9Q-36 13 -7 -8L-6 -21 -9 -23Z')+
    p(J,'M-4 -20H4L6 -5Q35 18 5 28H-5Q-34 16 -6 -5Z')+
    p(c,'M-16 7Q-8 2 0 5Q11 8 15 3C23 11 18 24 6 28H-6Q-23 19 -16 7Z')+
    p(c===R?F:A,'M-17 9Q-11 2 -1 5Q9 8 16 3Q12 13 -2 10Q-13 6 -17 9Z')+
    s(H,2,'M-3 -9L-5 -3Q-17 5 -14 13M12 21L8 24M-9 -25H9')+
    p(G,'M-6 -35H7V-29H-6Z')+s(R,3.2,'M-8 -17H10Q24 -14 25 -5L33 -2')+dot(H,-6,12,2.2)+dot(H,5,17,1.6)+dot(M,3,-1,2.4));
  const serpent=(x,y,z,a)=>at(x,y,z,a,
    p(K,'M-62 6Q-52 18 -20 10C1 -3 -44 -43 10 -36L35 -29 52 -20 26 -8 5 -14Q33 20 8 26Q52 31 58 4Q68 41 -6 35Q-44 38 -62 6Z')+
    p(T,'M-56 12Q-30 23 -13 10Q-7 2 -17 -11Q-30 -34 6 -33L32 -27 46 -20 27 -12 1 -18C-9 -17 4 -11 11 2Q21 24 -7 27Q42 36 58 13Q52 36 -7 32Q-46 35 -56 12Z')+
    p(A,'M-47 17Q-18 31 -3 10Q-1 5 -9 -10C-26 -37 19 -29 33 -23L5 -24Q-10 -24 -5 -16C8 0 15 16 -12 24Q-33 29 -47 17Z')+
    p(I,'M-5 -24L24 -24 41 -19 26 -16 11 -21Q-13 -26 -5 -13Q-11 -19 -5 -24Z')+
    s(G,1.2,'M-14 -18L-7 -21 -12 -24 -3 -26M-13 3L-8 -2 -4 3 1 0 5 6 11 5M-20 15L-14 16 -11 11')+
    p(K,'M20 -26L35 -22 28 -19 24 -21Z')+dot(Y,27,-23,1.8)+s(F,2,'M37 -16L48 -11 57 -14M48 -11L56 -6'));
  const bloom=(x,y,z,a,c=P)=>at(x,y,z,a,repeat(5,i=>g('rotate('+(72*i)+')',
    p(c,'M0 1Q-14 -7 -6 -14Q-1 -17 0 -12Q6 -18 9 -11Q11 -5 0 1Z')+
    p(H,'M0 -2L-5 -12 -2 -11 1 -3 6 -11 5 -6Z',.7)))+dot(R,0,0,4)+dot(G,0,0,2.6));
  const orchard=()=>p(K,'M151 6L113 15 117 3 107 15 98 17 92 10 94 18 76 23 103 20 116 17 139 17 151 13ZM0 61L39 54 47 43 44 56 70 47 43 62 20 66 4 79Z')+
    bloom(125,14,1,21)+bloom(98,19,.61,80)+bloom(42,53,1.13,42)+bloom(20,65,.74,6)+bloom(140,23,.55,0)+
    p(P,'M13 36Q17 27 24 32Q21 38 13 36ZM118 56Q123 47 131 50Q130 57 118 56ZM41 18Q47 19 49 25Q38 25 41 18Z');
  const lotus=(x,y,z,c=P)=>at(x,y,z,0,p(T,'M-58 20Q-39 10 -24 16L-16 23 10 16Q56 6 62 24L30 32 0 25 -20 33Z')+
    repeat(7,i=>at(0,20,1-Math.abs(3-i)*.047,[-74,74,-48,48,-25,25,0][i],
      p(R,'M0 4Q-30 -17 0 -54Q27 -23 0 4Z')+p(c,'M0 2Q-24 -19 0 -51Q22 -22 0 2Z')+
      p(H,'M0 1Q-21 -17 0 -50Q-11 -19 0 1Z')+s(F,.9,'M0 -2L1 -34',.85)))+
    dot(G,0,17,7)+s(H,1.2,'M-49 28H-22M10 25H45M-33 36H18'));
  const plume=(x,y,z,a,c=M)=>at(x,y,z,a,
    p(K,'M-52 4Q-27 -25 8 -19L3 -15Q18 -21 37 -13L34 -9 57 -4 40 7 21 10 23 13Q-23 25 -52 4Z')+
    p(c,'M-47 3Q-28 -18 3 -17L-6 -10Q16 -20 34 -12L24 -6 53 -4 39 5 14 10 19 12Q-21 22 -47 3Z')+
    p(H,'M-44 3Q-30 -15 3 -17L-5 -9 12 -15 31 -12 22 -5 53 -4Z')+
    s(D,1,'M-34 2L-23 -9M-24 2L-13 -11M1 -2L16 -10M16 -2L27 -7M-31 4L-19 11M-20 3L-7 12M-6 1L9 11M8 0L18 6M21 -2L30 5')+
    s(I,2,'M-61 9Q-20 -2 49 -4'));
  const fan=(x,y,z,a)=>at(x,y,z,a,
    repeat(7,i=>{const d=[-48,48,-32,32,-16,16,0][i];return at(0,21,1,d,plume(0,-30,.60,-90,i%2?M:I));})+
    s(K,8,'M0 13V38')+s(G,4,'M0 12V37')+p(R,'M-9 36Q5 32 4 40L-7 55 -4 44 -14 51Z')+
    jewel(0,18,T,1.2));
  const crane=(x,y,z,a)=>at(x,y,z,a,
    p(K,'M-60 32L-23 3 -52 -11 -40 -9 -55 -21 -38 -16 -60 -33Q-16 -28 2 -9Q23 -25 37 -17L65 -13 36 -10 14 4Q10 19 -6 23L-8 14 -17 14Z')+
    p(I,'M-38 -24Q-12 -18 3 -5Q31 -24 38 -13Q19 -10 9 2Q9 16 -3 19L-4 9 -21 12 -15 3 -31 -8 -21 -4 -34 -16 -20 -10Z')+
    p(M,'M-19 5L0 -2 8 1 0 6 -5 4 -14 9Z')+p(W,'M-3 2Q11 -33 25 -32Q37 -30 43 -48L43 -29 40 -16 36 -26 26 -23 16 -10 9 -6Z')+
    s(K,1.3,'M9 -6L23 -26 31 -26M14 -14L11 -7M-16 10L-39 31M-17 8L-49 26')+
    p(G,'M37 -15L66 -13 37 -12Z')+dot(R,33,-16,3)+dot(K,35,-13,1.6));
  const stars=(x,y,z,a)=>at(x,y,z,a,s(G,1.7,'M-48 -12L-30 -4 -12 -7 2 7 32 16 49 -7 13 -12 2 7')+
    [[-48,-12],[-30,-4],[-12,-7],[2,7],[32,16],[49,-7],[13,-12]].map(([i,j])=>dot(W,i,j,2.2)+glint(i,j,.85)).join(''));
  const oracle=(x,y,z,a=0)=>at(x,y,z,a,dot(K,0,0,37)+ring(0,0,35,G,1.6)+ring(0,0,32,O)+
    repeat(8,i=>g('rotate('+(45*i)+')',repeat(3,j=>s(G,2.5,'M-8 '+(-29+4*j)+(i&(1<<j)?'h16':'h6m4 0h6')))))+
    ring(0,0,17,G)+dot(I,0,0,15)+p(K,'M0 -15A15 15 0 0 1 0 15A7.5 7.5 0 0 1 0 0A7.5 7.5 0 0 0 0 -15Z')+dot(K,0,-7.5,2.8)+dot(H,0,7.5,2.8));
  const lightning=(x,y,z,a)=>at(x,y,z,a,
    p(V,'M24 -47L-26 5 -3 1 -27 50 28 -12 5 -7Z')+p(W,'M21 -44L-20 2 2 -3 -22 42 20 -8 0 -5Z')+
    s(H,1.5,'M-8 -11L-23 -12 -31 7 -45 18M9 1L33 -7 44 -29M18 1L24 13 38 17'));

  // Riverbank, field camp and the walls of the capital.
  const wall=(x,y,z,c=R)=>at(x,y,z,0,p(K,'M-112 5H112V56H-112Z')+
    repeat(12,i=>at(-104+18*i,0,1,0,p(B,'M-7 -3H7V10H12V50H-9V9H-7Z')+
      s(G,1.3,'M-7 7V-2H6V7M-9 10H9')+s(D,.9,'M-9 18H9M-9 29H9M-2 10V18M4 18V29')))+
    p(K,'M-37 54V-5H-29V-15H-21V-31H21V-15H29V-5H37V54Z')+
    p(c,'M-30 46V-5H-24V-17H-16V-26H16V-17H24V-5H30V46Z')+
    p(K,'M-12 52V20A12 12 0 0 1 12 20V52ZM-19 -12H19V-2H-19Z')+
    s(G,1.7,'M-14 50V20A14 14 0 0 1 14 20V50M-28 3H28M-21 -13V-4M21 -13V-4M-14 -10H14M0 -30V-44')+
    p(c,'M-1 -44Q-9 -51 -23 -44L-19 -41 -25 -37Q-11 -43 -1 -36Z')+
    repeat(5,i=>s(I,1.5,'M'+(i*7-14)+' -12v9'))+
    repeat(2,i=>at(0,-15+i*14,.82+i*.33,0,
      p(K,'M-41 -9Q-16 -7 -8 -17H8Q16 -7 41 -9L32 1H-32Z')+
      s(G,2,'M-39 -8Q-16 -6 -8 -16H8Q16 -6 39 -8M-33 -2H33')+
      s(O,1.4,'M-16 -7H16M-6 -11H6')))+dot(F,-23,11,3.5)+dot(F,23,11,3.5));
  const barge=(x,y,z,a,c=R)=>at(x,y,z,a,s(K,4,'M-1 -42V13M21 -26V8')+
    p(c,'M-2 -42Q-12 -47 -38 -40L-30 -36 -42 -32Q-14 -37 -2 -33ZM22 -24H44L37 -19 47 -15H22Z')+
    p(I,'M-4 -31Q-18 -24 -33 -24Q-27 -10 -43 2L-3 -2ZM3 -29Q19 -21 19 -5L3 -3Z')+
    s(O,1.6,'M-30 -20L-6 -25M-30 -14L-7 -18M-34 -7L-6 -10M4 -21L16 -17M5 -14L16 -11')+
    p(K,'M-62 0L-42 4 -35 0 32 0 36 4 61 -5 53 11 34 24H-37L-55 15Z')+
    p(O,'M-56 4Q5 17 55 1L46 14 27 22H-33L-48 14Z')+p(c,'M-39 9H38L31 15H-35Z')+
    s(G,1.5,'M-55 5Q5 17 55 1M-43 15L-32 19H33L48 11M0 -41V2M21 -26V2')+
    s(M,1.7,'M-72 20L-47 18 -19 24 26 24 60 16 76 18M-38 29H22M15 34H44')+
    p(H,'M-63 23L-33 21 3 26 -10 27ZM17 25L49 15 65 17Z'));
  const camp=(x,y,z,c=R)=>at(x,y,z,0,repeat(3,i=>at([-40,40,0][i],[3,3,0][i],i<2?.65:1,0,
    s(K,4,'M0 -40V-14')+p(c,'M0 -41L-23 -38 -15 -34 -30 -31 -3 -33Z')+
    p(K,'M-48 21Q-23 6 -6 -21H6Q20 4 48 21L40 22V34H-40V22Z')+
    p(I,'M-42 20Q-19 5 -5 -18H0L-15 21Z')+p(D,'M-14 20L1 -19 40 19Z')+
    p(O,'M-36 23H35V32H-36Z')+p(K,'M-9 34L0 10 11 34Z')+
    s(G,1.6,'M-41 20H39M0 -38V-17M-37 24V33M36 24V33')+
    s(c,3,'M-21 15L-1 -17M22 16L2 -17M-39 27H-11M11 27H39'))));
  const drum=(x,y,z,a,c=R)=>at(x,y,z,a,p(K,'M-23 -28H16C45 -28 48 27 14 29H-20Z')+
    p(c,'M-17 -25H17C42 -25 42 24 15 26H-17Z')+p(O,'M-5 15H32L25 24H-5Z')+
    s(G,2,'M12 -24Q34 1 11 25M-4 -17L23 -10 3 -1 25 9 0 17')+
    '<ellipse cx="-14" rx="24" ry="28" fill="'+I+'" stroke="'+K+'" stroke-width="4"/>'+
    '<ellipse cx="-14" rx="20" ry="24" fill="none" stroke="'+O+'" stroke-width="2.5" stroke-dasharray="2 4"/>'+
    dot(c,-14,0,12)+jewel(-14,0,T,1.03)+s(K,4,'M-36 33L-13 26 12 33M-24 30L-4 19'));
  const sticks=()=>s(K,5,'M43 10L82 44M114 10L65 39')+s(G,2.6,'M43 10L82 44M114 10L65 39')+dot(R,82,44,5)+dot(R,65,39,5)+glint(76,33,.9);
  const grain=(x,y,z,a)=>at(x,y,z,a,repeat(5,i=>at(0,27,1-Math.abs(i-2)*.08,[-37,37,-17,17,0][i],
    s(K,4,'M0 9V-56')+s(G,2,'M0 9V-56')+
    p(G,'M0 -8Q-12 -12 -14 -33L0 -16Q8 -27 17 -28L0 -9ZM0 -19L-11 -31 -13 -40 -2 -32 -10 -43 -10 -49 -1 -41 -4 -55 0 -65 3 -55 1 -42 8 -52 11 -51 5 -37 13 -42 10 -33 2 -25Z')+
    s(H,1.2,'M0 -63V-29M-10 -45L0 -35 8 -47M-11 -36L0 -27 10 -38')))+
    p(R,'M-9 9L11 13 30 14 8 20 18 28 0 20 -19 27 -12 18 -33 12Z')+s(H,1.2,'M-10 14L6 18 18 15'));
  const cup=(x,y,z,a)=>at(x,y,z,a,s(K,6,'M-11 8L-22 33M13 5L19 32M-1 13V36M18 -14Q40 -7 15 3')+
    s(G,2,'M-11 8L-22 33M13 5L19 32M-1 13V36M18 -14Q40 -7 15 3')+
    p(K,'M-32 -27L-12 -20 0 -24 14 -19 34 -27 19 -8 16 11 4 18 -14 13 -20 -8Z')+
    p(O,'M-25 -22L-10 -16 10 -16 26 -22 16 -9 13 9 2 14 -10 11 -16 -9Z')+
    p(G,'M-25 -22L-11 -19 10 -19 26 -22 14 -13H-14Z')+
    s(H,1.9,'M-24 -21L0 -18 24 -21M-13 -8H14M-11 -29V-16M9 -29V-16M-10 9L3 12 12 8')+
    jewel(0,0,T,.84)+dot(G,-11,-29,3.2)+dot(G,9,-29,3.2));
  const chain=(x,y,z,a)=>at(x,y,z,a,repeat(5,i=>at((i-2)*24,0,1,0,
    '<rect x="-17" y="-9" width="34" height="18" rx="9" fill="none" stroke="'+K+'" stroke-width="8"/>'+
    '<rect x="-17" y="-9" width="34" height="18" rx="9" fill="none" stroke="'+(i%2?G:M)+'" stroke-width="4.6"/>'+
    s(H,1.3,'M-15 -6L-10 -10H8M16 4L12 8')+(i?s(i%2?M:G,4,'M-24 8L-15 8Q-7 7 -7 0'):'') )));
  const tablets=(x,y,z,a,c=T)=>at(x,y,z,a,repeat(3,i=>at(0,24,1,[-32,32,0][i],
    p(K,'M-15 4V-50L0 -65 15 -50V4L0 12Z')+p(G,'M-12 2V-49L0 -61 12 -49V2L0 9Z')+
    p(c,'M-9 0V-48L0 -57 9 -48V0L0 6Z')+dot(K,0,-46,4)+dot(H,0,-46,2)+
    jewel(0,-26,i===2?R:T,1.12)+s(G,1.4,'M-5 -13L0 -8 5 -13M-5 -8L0 -3 5 -8'))));
  const bullseye=(x,y,z)=>at(x,y,z,0,dot(K,0,0,34)+dot(I,0,0,31)+dot(R,0,0,26)+dot(I,0,0,20)+dot(R,0,0,15)+dot(Y,0,0,8));

  // Each entry is staged for its own cost window, gesture and card effect.
  const album=Object.freeze({
    strike:()=>gale()+cut(77,33,.84,-16)+blade(77,41,1.07,-25)+glint(132,15,1.3)+sparks(),
    defend:()=>swirls(M)+blade(81,39,.95,-32)+pavise(74,44,.92,12)+glint(97,23,1.15),
    qinglong:()=>swirls()+dragon(69,33,.85,-5)+crescent(85,57,.86,-17)+sparks(A),
    qimou:()=>night()+stars(80,23,.92,-7)+manuscript(91,46,.76,15)+pouch(59,46,.94,-15)+glint(49,35,.8),
    lianhuan:()=>gale(G)+bow(60,44,.98,-21)+arrow(83,35,.89,-20)+arrow(86,53,.92,-20)+sparks(),
    haoling:()=>landscape(80)+banner(49,40,.91,-20)+flip(banner(47,39,.84,-16,B))+seal(77,48,1.05,-6)+glint(71,18,.84),
    wushuang:()=>flash()+tiger(69,34,1.02,-6)+cut(78,46,.95,-6)+halberd(80,53,.96,-16)+sparks(),
    huogong:()=>landscape(81,F)+embers(77,74,.88)+barge(80,49,.79,5)+embers(61,84,.59)+sparks(F),
    duji:()=>swirls(A)+serpent(70,43,.99,-12)+drop(106,49,.58,T)+glint(99,47,.87),
    caochuan:()=>landscape(60)+arrow(102,20,.58,151)+arrow(117,32,.47,151)+arrow(59,27,.47,155)+barge(73,53,.95,-4,T),
    taoyuan:()=>landscape(77,P)+orchard()+cup(49,53,.69,14)+cup(104,53,.69,-15)+cup(77,38,.91,0)+glint(94,19,.95),
    junling:()=>landscape(77,F)+ranks(77,54,1.37,R)+tablets(78,42,1,8,R)+sparks(),
    tiebi:()=>landscape(114)+wall(72,39,1.05,T)+pavise(80,49,.82,-6,B)+glint(65,25,.94),
    jilie:()=>gale(F)+rider(61,31,.84,-7,T)+rider(90,53,.92,-10)+sparks(),

    yanyue:()=>flip(gale(A))+cut(72,40,1,160,A)+crescent(68,36,.92,166)+glint(30,57,1.2),
    zhongyi:()=>landscape(61)+orchard()+pavise(82,44,.96,4,T)+cloud(51,63,.76)+bloom(112,59,.89,7),
    qianli:()=>landscape(95,F)+cloud(52,19,.64)+rider(76,46,1.04,-9,T)+cut(58,69,.6,4,G),
    juyi:()=>landscape(80)+banner(61,38,.87,-12,T)+flip(banner(48,37,.89,-12,R))+ranks(76,63,1.33,T)+sparks(G),
    danqi:()=>gale(A)+ranks(75,53,1.24,B)+rider(68,44,1.14,-13,T)+cut(77,62,.8,0,A),
    qinglongwu:()=>swirls(T)+cut(81,29,.89,-4,A)+dragon(75,42,1.02,-10)+cut(77,56,1,9,H)+sparks(A),
    yibao:()=>landscape(76)+ranks(75,42,1.23,T)+pavise(53,52,.74,-10,T)+pavise(103,51,.74,10,T)+glint(80,39),
    pojun:()=>flash(G)+pavise(91,42,.92,16,R)+crescent(76,46,.89,-18)+glint(94,35,1.42)+sparks(),
    guanxi:()=>landscape(93,F)+wall(86,41,.98)+crescent(76,42,.9,-16)+drop(98,54,.6)+sparks(F),
    lianzhan:()=>gale(G)+drum(67,37,.98,-16,T)+blade(85,50,.89,-22)+glint(94,46,1.2)+sparks(),
    yidao:()=>gale(A)+crescent(64,32,.76,-13)+crescent(95,56,.82,-13)+cut(99,50,.7,-8,H),
    qinying:()=>night()+ranks(78,42,1.18,T)+pavise(43,51,.62,-16)+pavise(111,51,.62,16)+pavise(77,46,.88,0,B),

    bagua:()=>night()+swirls(M)+oracle(77,41,1.05,15)+glint(48,21)+glint(103,63,.75),
    kongcheng:()=>landscape(105,I)+wall(78,42,.86,T)+cloud(41,55,.94)+cloud(113,61,1.15)+cloud(68,68,.72,M),
    jiecaodong:()=>swirls(A)+cloud(112,16,.83)+fan(79,41,.97,-27)+cloud(46,62,1.05)+cut(89,55,.71,5,A),
    lianji:()=>swirls(V)+chain(75,42,.91,24)+chain(75,42,.91,-24)+jewel(75,42,V,1.99)+glint(76,40),
    shanchang:()=>landscape(98)+manuscript(66,44,.91,-13)+fan(98,46,.81,23)+glint(86,55),
    xinghuo:()=>night()+embers(51,81,.75)+embers(103,89,.72)+stars(80,25,1,-12)+sparks(F),
    yingxin:()=>night()+banner(39,43,.74,-14,B,false)+banner(115,48,.66,12,T,false)+banner(80,41,.9,7,T)+cloud(108,43,1.16)+cloud(59,60,1.4),
    zhouyuji:()=>landscape(85)+barge(105,38,.69,3,T)+barge(55,53,.8,-3,R)+cloud(111,63,.8),
    mouduan:()=>night()+tablets(59,44,.92,-12,T)+fan(100,42,.91,19)+glint(82,53,.86),
    wuhou:()=>night()+dragon(74,51,.87,1,T)+stars(81,25,1.03,-11)+glint(117,37,.83),
    kuce:()=>gale(A)+chain(75,40,.96,17)+drop(79,39,1.02,T)+sparks(A),
    fenglei:()=>night()+swirls(V)+lightning(77,42,.98,10)+lightning(109,32,.49,18)+sparks(V),

    gonglian:()=>gale(P)+bow(60,47,.86,-17)+bow(92,36,.91,-16)+arrow(79,39,1.01,-17)+glint(130,24),
    tupo:()=>landscape(56)+rider(63,43,.95,-7)+bow(103,39,.91,-14)+arrow(91,40,.82,-14)+sparks(),
    jianshu:()=>gale(F)+cut(65,38,.99,-6,G)+arrow(75,42,1.1,-24)+glint(127,19,1.28)+sparks(),
    liandao:()=>night()+ranks(75,62,1.34,B)+arrow(63,26,.77,-15)+arrow(93,38,.77,-15)+arrow(63,55,.77,-15)+sparks(P),
    qiaoying:()=>landscape(92,P)+orchard()+crane(76,44,1,-2)+cut(74,55,.87,-6,P),
    yitian:()=>landscape(92,F)+bow(69,44,1.08,-33)+arrow(68,44,1,-33)+glint(100,23,.92),
    lianhua:()=>swirls(P)+lotus(76,43,1.04)+bloom(125,32,.44,9)+bloom(39,22,.51,15)+glint(78,54),
    huashe:()=>swirls(P)+orchard()+arrow(76,44,1,-20)+drop(108,45,.43,T)+bloom(51,51,.67,-13),
    lianying:()=>landscape(91,F)+camp(77,48,.98)+arrow(54,35,.7,-26)+arrow(106,33,.68,-25)+arrow(79,53,.7,-26),
    yidong:()=>swirls(P)+plume(69,31,.88,-19,P)+plume(88,53,.86,159,I)+glint(112,53),
    chuanxin:()=>gale(F)+bullseye(102,39,.99)+arrow(58,53,.79,-19)+glint(106,37,1.5)+sparks(),
    jibao:()=>landscape(105)+crane(80,34,.9,6)+manuscript(66,61,.57,6)+glint(65,44),

    tuntian:()=>landscape(92,G)+camp(100,54,.75,B)+grain(56,40,.97,-13)+sparks(G),
    tieqi:()=>gale(M)+tiger(57,38,.92,-8,G)+steed(94,49,.89,-8,B)+sparks(),
    junjin:()=>landscape(122)+banner(39,44,.82,-20,B)+banner(114,46,.8,18,R)+banner(82,39,.95,0,B)+ranks(75,62,1.32,B),
    xiongbi:()=>landscape(95)+wall(75,41,.92,B)+ranks(75,60,1.35,B)+cloud(118,38,.61),
    jianxiong:()=>night()+serpent(75,42,1.07,-9)+seal(73,54,.78,9,R)+glint(58,35,1.05),
    xiaoling:()=>landscape(66,M)+manuscript(65,42,.91,-11)+tablets(99,45,.84,21,B),
    qunxiong:()=>night()+banner(38,46,.75,-15,T)+flip(banner(35,47,.77,-20,R))+banner(91,35,.81,5,B)+seal(77,52,.91,-8),
    shengming:()=>flip(gale(M))+drum(92,42,1.09,18,B)+arrow(73,43,1.02,202,R)+glint(42,30)+sparks(),
    jianbing:()=>landscape(87,M)+ranks(73,47,1.28,B)+pavise(77,44,.95,-7,B)+sparks(M),
    junshang:()=>landscape(62)+grain(51,44,.88,-20)+grain(101,46,.85,19)+pouch(77,46,.91,-4,B),
    wuwei:()=>gale(M)+banner(77,43,.97,-8,B)+rider(50,54,.74,-11,B)+rider(105,48,.72,-12,B)+sparks(),
    zhaoxian:()=>night()+manuscript(72,45,1,4)+plume(85,34,.89,-32,I)+glint(36,71,1.02),

    fennu:()=>flash()+tiger(76,39,1.09,-5)+sparks(Y),
    huaji:()=>gale()+cut(70,36,.8,-6,G)+halberd(81,42,1.02,-21)+glint(124,26,1.24)+sparks(F),
    xuezhai:()=>swirls(R)+chain(75,42,.99,-21)+drop(77,41,1.03)+drop(110,52,.31)+glint(64,44),
    chijian:()=>gale()+steed(76,43,1.12,-8)+cut(62,62,.7,3,F)+sparks(),
    shuangji:()=>flash(R)+halberd(73,42,.9,-22)+halberd(76,42,.89,201)+glint(77,40,1.52),
    baonu:()=>night()+embers(76,82,.99)+tiger(76,42,.91,3,R)+embers(78,95,.46)+sparks(),
    ranxue:()=>embers(76,84,1.09)+drop(76,40,.99)+drop(110,33,.39)+sparks(Y),
    tianxia:()=>night()+tiger(77,36,1.02,2,R)+halberd(77,58,1,-10)+cut(82,53,.86,12,G)+sparks(F),
    xiongmeng:()=>gale(F)+tiger(75,41,1,8)+cut(70,33,.84,-7)+cut(76,45,.78,-8,G)+cut(85,54,.76,-9)+sparks(),
    yanren:()=>landscape(77,G)+orchard()+pouch(66,44,.96,-11,R)+cup(101,49,.84,13)+glint(102,38,.77),
    zhanqi:()=>swirls(F)+steed(65,40,.97,-12)+pavise(103,50,.75,17,R)+glint(109,31),
    dangguan:()=>landscape(112,F)+wall(71,40,.91,R)+halberd(83,50,.97,-19)+sparks(F),

    duanliang:()=>gale(G)+grain(77,43,.99,16)+blade(74,42,1,-17)+cut(84,40,.87,-3)+sparks(),
    yingji:()=>landscape(84,P)+camp(65,50,.88,T)+potion(96,41,1,17,R)+glint(79,41,1.1),
    guji:()=>night()+banner(74,45,1.03,-13,R)+cloud(75,64,1.1,M),
    zhuangji:()=>flash(G)+pavise(81,44,.95,-24,O)+cut(57,46,.77,-7)+glint(110,32,1.48)+sparks(),
    zhentu:()=>landscape(96)+manuscript(74,42,1.17,-5)+oracle(78,43,.74,7),
    duyao:()=>swirls(A)+potion(68,44,.97,-17,T)+drop(103,43,.56,T)+glint(53,51,.76)+sparks(A),
    bensi:()=>gale(I)+rider(78,43,1.14,-13,R)+sparks(),
    lianshe:()=>gale(G)+arrow(66,34,.88,-23,T)+arrow(89,51,.9,-23)+glint(121,37),
    jianbi:()=>landscape(77,M)+wall(106,33,.73,T)+wall(51,53,1.19,B)+cloud(89,59,1.13),
    fengcheng:()=>night()+embers(73,75,1.05)+wall(79,49,.94,R)+embers(100,89,.63)+sparks(F),
    shoucang:()=>landscape(106)+camp(87,45,.85,T)+grain(54,46,.88,-18)+pouch(84,53,.71,10,T),
    zonghenggong:()=>swirls(G)+bow(71,42,.98,-8,O)+arrow(77,41,.98,22)+arrow(74,43,.95,-26,T)+glint(77,41,1.25),
    quest_tulu:()=>night()+manuscript(75,42,1.07,-9)+chain(78,44,.78,9)+jewel(77,44,T,1.87)+glint(74,38,.88),
    quest_resolved:()=>flash(G)+manuscript(65,41,.95,-12)+seal(96,46,.89,7)+glint(90,18)+sparks(),
    qingqi:()=>landscape(107,F)+rider(51,39,.71,-11,T)+rider(95,52,.8,-6,R),
    hujun:()=>landscape(113)+camp(67,39,.78,T)+banner(105,43,.91,4,T)+ranks(73,66,1.18,T),
    longwei:()=>swirls(A)+dragon(74,33,.89,-7,T)+rider(75,55,.85,-11,T)+sparks(),
    huanshe:()=>swirls(M)+bow(53,46,.78,-29,B)+bow(91,36,.83,-27,T)+plume(74,42,.97,-27,I),
    jiecang:()=>swirls(A)+cloud(68,20,.83)+plume(76,41,1.06,-23,M)+cut(81,54,.85,1,H),
    feishi:()=>gale(G)+banner(86,41,.92,14,T)+arrow(76,42,1.1,-18)+glint(122,26),

    oath_guard:()=>night()+orchard()+pavise(74,44,.94,0,T)+bloom(96,57,1.12,13,P)+glint(64,20),
    thought_spring:()=>night()+stars(76,27,1.15,-3)+fan(85,51,.81,19)+cloud(47,58,.88,I),
    arrows_on_discard:()=>gale(P)+plume(65,32,.9,-24,P)+arrow(82,48,1.06,-21,R)+sparks(P),
    granary_support:()=>night()+banner(105,39,.86,9,B)+grain(53,39,.91,-11)+pavise(85,51,.72,4,B),
    blood_courage:()=>swirls(F)+drop(75,38,.94)+halberd(81,50,.93,-18)+sparks(F),
    victory_drum:()=>flash(Y)+drum(77,47,1.08,6)+sticks()+sparks(),
    wisdom_on_draw:()=>night()+oracle(76,51,.79,18)+stars(78,24,1.13,2)+glint(64,26),
    toxic_reversal:()=>swirls(T)+serpent(72,42,1.08,8)+potion(69,44,.82,-14)+sparks(A),
    hold_line:()=>night()+camp(88,46,.86,B)+ranks(74,64,1.31,B)+cloud(49,53,.92,M),
    fleeting_blade:()=>gale(P)+crane(67,40,1.01,-6)+blade(89,54,.86,-19)+sparks(P),
    yidao_x:()=>swirls(T)+cut(54,32,.8,-14,A)+cut(85,43,.87,-14,H)+crescent(77,43,.97,-24)+cut(88,54,.75,-12,A)+sparks(),
    xingpan_tutor:()=>night()+oracle(67,41,1,0)+stars(84,29,.86,1)+plume(99,49,.85,-34,M),
    feiyu_copy:()=>night()+swirls(P)+plume(63,33,.85,-13,P)+plume(91,52,.85,166,M)+glint(77,43,1.1),
    muji:()=>landscape(76)+manuscript(74,36,.89,4)+pavise(54,51,.7,-15,B)+pavise(92,51,.7,15,T),
    huaji_x:()=>embers(78,81,.96)+cut(75,45,.88,-13,G)+halberd(78,41,1.04,-24)+glint(113,26,1.18)+sparks(),
    x_bulwark:()=>landscape(78)+wall(109,36,.69,T)+wall(42,42,.8,B)+camp(79,54,.83,R),
    field_recruit:()=>landscape(117,F)+camp(77,41,.96)+blade(78,47,.94,-24)+glint(107,33),
    cursed:()=>night()+banner(64,39,1.02,-31,U,false)+chain(76,57,.77,13)+lightning(81,34,.87,6)+sparks(V),
  });
  const cache=new Map();
  function picture(card) {
    const id=typeof card?.id==='string' && Object.prototype.hasOwnProperty.call(album,card.id)
      ? card.id : 'quest_tulu';
    if(!cache.has(id)) cache.set(id,'<svg xmlns="http://www.w3.org/2000/svg" class="card-picture" aria-hidden="true" focusable="false" viewBox="0 0 150 82" preserveAspectRatio="xMidYMid slice" stroke-linecap="round" stroke-linejoin="round">'+album[id]()+'</svg>');
    return cache.get(id);
  }
  globalThis.ScrollCards=Object.freeze({picture});
})();
