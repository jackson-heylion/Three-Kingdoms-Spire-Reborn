'use strict';
const assert = require('node:assert/strict');
const {test} = require('node:test');
const {serve,origin} = require('../origin.cjs');
const files = new Map([
  ['index.html', Buffer.from('start')], ['game.wasm', Buffer.from([0,97,115,109])],
  ['local.woff2',Buffer.from('font')],['bad.txt',Buffer.from('not served')]
]);
const get = url => serve(files,{url,method:'GET'});

test('local document and typed WASM use a restrictive policy',async()=>{
  const page=get(origin);
  assert.equal(await page.text(),'start');
  assert.equal(page.headers.get('X-Content-Type-Options'),'nosniff');
  const csp=page.headers.get('content-security-policy');
  assert.match(csp,/script-src 'self' 'wasm-unsafe-eval'/);
  assert.doesNotMatch(csp,/\s'unsafe-eval'/);
  assert.match(csp,/frame-ancestors 'none'/);
  assert.match(csp,/font-src 'self'/);
  assert.equal(get(origin+'local.woff2').headers.get('Content-Type'),'font/woff2');
  const wasm=get(origin+'game.wasm');
  assert.equal(wasm.headers.get('Content-Type'),'application/wasm');
  assert.deepEqual([...new Uint8Array(await wasm.arrayBuffer())],[0,97,115,109]);
});
test('the provider is read-only and serves no unlisted paths',()=>{
  for(const url of ['https://example.org/index.html','file:///etc/hosts',
    'tks://campaign.invalid/', 'tks://campaign@elsewhere/', 'tks://other/index.html'])
    assert.equal(get(url).status,403);
  for(const suffix of ['../package.json','%2findex.html','./index.html','index.html?q=1',
    'index.html#frame','main.cjs','assets.json','__proto__','constructor','%00','\\index.html'])
    assert.equal(get(origin+suffix).status,404);
  assert.equal(get(origin+'bad.txt').status,415);
  assert.equal(serve(files,{method:'POST',url:origin}).status,405);
});
