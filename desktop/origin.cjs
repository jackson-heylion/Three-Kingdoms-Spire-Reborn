'use strict';

const origin = 'tks://campaign/';
const types = {
  html:'text/html; charset=utf-8', js:'text/javascript; charset=utf-8', css:'text/css; charset=utf-8',
  woff2:'font/woff2', svg:'image/svg+xml', png:'image/png', wasm:'application/wasm', webmanifest:'application/manifest+json'
};
const policy = [
  "default-src 'none'", "script-src 'self' 'wasm-unsafe-eval'", "connect-src 'self'",
  "font-src 'self'", "img-src 'self' blob:", "style-src 'self' 'unsafe-inline'", "manifest-src 'self'",
  "object-src 'none'", "base-uri 'none'", "form-action 'none'", "frame-ancestors 'none'"
].join('; ');

function serve(assets,{method,url}){
  if(method !== 'GET') return new Response(null,{status:405});
  if(!url.startsWith(origin)) return new Response(null,{status:403});
  // Never resolve a URL to a local path. Only exact, preloaded names can match.
  const name = url.slice(origin.length) || 'index.html';
  if(!assets.has(name)) return new Response(null,{status:404});
  const ext = name.split('.').pop();
  if(!Object.hasOwn(types,ext)) return new Response(null,{status:415});
  return new Response(assets.get(name), {headers:{
    'Content-Type':types[ext], 'Content-Security-Policy':policy,
    'Cache-Control':'no-store', 'X-Content-Type-Options':'nosniff'
  }});
}
module.exports = {serve, origin};
