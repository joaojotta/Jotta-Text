import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs/promises';
import path from 'node:path';
import os from 'node:os';
import { spawn } from 'node:child_process';
import { once } from 'node:events';

test('bundled preview reloads and confines requests to the project', async()=>{
  const temp=await fs.mkdtemp(path.join(os.tmpdir(),'litefront-preview-'));
  const project=path.join(temp,'project');await fs.mkdir(project);
  await fs.writeFile(path.join(project,'index.html'),'<h1>Hello</h1>');
  await fs.writeFile(path.join(project,'index.php'),'SECRET PHP SOURCE');
  await fs.writeFile(path.join(temp,'outside.txt'),'outside');
  await fs.symlink(path.join(temp,'outside.txt'),path.join(project,'escape.txt'));
  const child=spawn(process.execPath,['tools/preview.mjs',project],{
    env:{...process.env,LITEFRONT_PREVIEW_PORT:'0',LITEFRONT_PHP_CGI:path.join(temp,'missing-php-cgi')},stdio:['ignore','pipe','pipe']});
  let errors='';child.stderr.on('data',chunk=>errors+=chunk);
  try {
    const output=await Promise.race([
      once(child.stdout,'data').then(([chunk])=>chunk.toString()),
      once(child,'exit').then(()=>{throw new Error(errors || 'preview exited');}),
      new Promise((_,reject)=>{const timer=setTimeout(()=>reject(new Error('preview startup timeout')),5000);timer.unref();}),
    ]);
    const url=new URL(output.trim());
    assert.equal(url.hostname,'127.0.0.1');
    const response=await fetch(url);
    assert.equal(response.status,200);
    assert.match(await response.text(),/data-litefront-reload/);
    assert.equal((await fetch(new URL('/escape.txt',url))).status,403);
    const php=await fetch(new URL('/index.php',url));
    assert.equal(php.status,503,'PHP without a runtime should be unavailable');
    assert.doesNotMatch(await php.text(),/SECRET PHP SOURCE/);
    assert.equal((await fetch(new URL('/missing',url))).status,404);
    const status=new URL('/__litefront_status',url);
    const previous=await (await fetch(status)).text();
    await fs.writeFile(path.join(project,'new.css'),'body { color: red; }');
    await new Promise(resolve=>setTimeout(resolve,1200));
    assert.notEqual(await (await fetch(status)).text(),previous);
  } finally {
    if(child.exitCode===null&&child.signalCode===null){child.kill();await once(child,'exit');}await fs.rm(temp,{recursive:true,force:true});
  }
});

test('editor buffers stream without saving, push reloads and remain confined',async()=>{
  const temp=await fs.mkdtemp(path.join(os.tmpdir(),'jotta-text-live-'));
  const project=path.join(temp,'project');await fs.mkdir(project);
  await fs.writeFile(path.join(project,'index.html'),'<h1>Saved</h1>');
  await fs.writeFile(path.join(project,'style.css'),'body{color:black}');
  await fs.writeFile(path.join(project,'app.js'),'console.log("saved")');
  await fs.writeFile(path.join(temp,'outside.txt'),'private');
  await fs.symlink(temp,path.join(project,'escape'));
  const child=spawn(process.execPath,['tools/preview.mjs',project,'index.html','','--editor'],{
    env:{...process.env,LITEFRONT_PREVIEW_PORT:'0',LITEFRONT_PHP_CGI:path.join(temp,'missing-php-cgi')},stdio:['pipe','pipe','pipe']});
  let errors='';child.stderr.on('data',chunk=>errors+=chunk);
  const snapshot=files=>child.stdin.write(JSON.stringify({files})+'\n');
  const output=once(child.stdout,'data');
  snapshot({'index.html':'<h1>Unsaved é</h1>','style.css':'body{color:red}','app.js':'console.log("unsaved")','fresh.html':'<p>New buffer</p>',
    '../outside.txt':'leak','escape/outside.txt':'leak','index.php':'<?php secret ?>'});
  let events;
  try{
    const [chunk]=await Promise.race([output,once(child,'exit').then(()=>{throw Error(errors||'preview exited');}),
      new Promise((_,reject)=>{const timer=setTimeout(()=>reject(Error('preview startup timeout')),5000);timer.unref();})]);
    const url=new URL(chunk.toString().trim());
    const html=await(await fetch(url)).text();
    assert.match(html,/<h1>Unsaved é<\/h1>/);
    assert.match(html,/EventSource/);
    assert.equal(await(await fetch(new URL('/style.css',url))).text(),'body{color:red}');
    assert.equal(await(await fetch(new URL('/app.js',url))).text(),'console.log("unsaved")');
    assert.match(await(await fetch(new URL('/fresh.html',url))).text(),/New buffer/);
    assert.equal((await fetch(new URL('/escape/outside.txt',url))).status,403);
    assert.equal((await fetch(new URL('/index.php',url))).status,404,'unsaved PHP buffers are never served or run');
    const head=await fetch(url,{method:'HEAD'});assert.equal(await head.text(),'');assert.ok(Number(head.headers.get('content-length'))>0);
    const initial=await(await fetch(new URL('/__litefront_status',url))).text();
    const eventResponse=await fetch(new URL('/__litefront_events',url));events=eventResponse.body.getReader();
    assert.match(new TextDecoder().decode((await events.read()).value),new RegExp(initial));
    snapshot({'index.html':'<h1>Typing again</h1>'});
    const update=await Promise.race([events.read(),new Promise((_,reject)=>{const timer=setTimeout(()=>reject(Error('reload event timeout')),2000);timer.unref();})]);
    assert.match(new TextDecoder().decode(update.value),/data:/);
    assert.notEqual(await(await fetch(new URL('/__litefront_status',url))).text(),initial);
    assert.match(await(await fetch(url)).text(),/Typing again/);
    assert.equal(await fs.readFile(path.join(project,'index.html'),'utf8'),'<h1>Saved</h1>');
    assert.equal(await fs.readFile(path.join(project,'style.css'),'utf8'),'body{color:black}');
    assert.equal(await fs.readFile(path.join(project,'app.js'),'utf8'),'console.log("saved")');
    assert.equal(await(await fetch(new URL('/style.css',url))).text(),'body{color:black}','closing/discarding a buffer should return to disk');
    snapshot({});
    for(let attempt=0;attempt<50;attempt++){
      if((await(await fetch(url)).text()).includes('<h1>Saved</h1>'))break;
      await new Promise(resolve=>setTimeout(resolve,20));
    }
    assert.match(await(await fetch(url)).text(),/<h1>Saved<\/h1>/);
    assert.equal((await fetch(new URL('/fresh.html',url))).status,404);
  }finally{
    if(events)await events.cancel();if(child.exitCode===null&&child.signalCode===null){child.kill();await once(child,'exit');}await fs.rm(temp,{recursive:true,force:true});
  }
});

test('PHP files run through php-cgi with CGI variables and live reload',{skip:process.platform==='win32'&&'uses a POSIX shell script as php-cgi'},async()=>{
  const temp=await fs.mkdtemp(path.join(os.tmpdir(),'jotta-text-php-'));
  const project=path.join(temp,'project');await fs.mkdir(path.join(project,'blog'),{recursive:true});
  await fs.writeFile(path.join(project,'index.php'),'<?php echo "root"; ?>');
  await fs.writeFile(path.join(project,'blog','post.php'),'<?php echo "post"; ?>');
  await fs.writeFile(path.join(project,'redirect.php'),'<?php header("Location: /"); ?>');
  await fs.writeFile(path.join(project,'api.php'),'<?php echo "{}"; ?>');
  // A stand-in for php-cgi that echoes the CGI request it received.
  const fake=path.join(temp,'php-cgi');
  await fs.writeFile(fake,`#!/bin/sh
body=$(cat)
case "$SCRIPT_FILENAME" in
  *redirect.php) printf 'Location: /\r\n\r\n';;
  *api.php) printf 'Status: 201 Created\r\nContent-Type: application/json\r\nSet-Cookie: a=1\r\nSet-Cookie: b=2\r\n\r\n{"ok":true}';;
  *) printf 'X-Powered-By: fake\n\n<p>%s%s|%s|%s|%s|%s|%s|%s|%s</p>' "$HTTP_PROXY" "$REQUEST_METHOD" "$SCRIPT_NAME" "$SCRIPT_FILENAME" "$QUERY_STRING" "$REDIRECT_STATUS" "$HTTP_X_TEST" "$(pwd)" "$body";;
esac
`);
  await fs.chmod(fake,0o755);
  const child=spawn(process.execPath,['tools/preview.mjs',project,'index.php'],{
    env:{...process.env,LITEFRONT_PREVIEW_PORT:'0',LITEFRONT_PHP_CGI:fake,HTTP_PROXY:'http://evil.invalid'},stdio:['ignore','pipe','pipe']});
  let errors='';child.stderr.on('data',chunk=>errors+=chunk);
  try{
    const [chunk]=await Promise.race([once(child.stdout,'data'),once(child,'exit').then(()=>{throw Error(errors||'preview exited');}),
      new Promise((_,reject)=>{const timer=setTimeout(()=>reject(Error('preview startup timeout')),5000);timer.unref();})]);
    const url=new URL(chunk.toString().trim());
    assert.equal(url.pathname,'/index.php');
    const real=await fs.realpath(project);
    const index=await fetch(new URL('/',url),{headers:{'X-Test':'hello'}});
    assert.equal(index.status,200);
    assert.equal(index.headers.get('x-powered-by'),'fake');
    assert.match(index.headers.get('content-type'),/^text\/html/);
    const html=await index.text();
    assert.ok(html.includes(`<p>GET|/index.php|${path.join(real,'index.php')}||200|hello|${real}|</p>`),html);
    assert.match(html,/data-litefront-reload/);
    const post=await(await fetch(new URL('/blog/post.php?x=1&y=2',url),{method:'POST',body:'name=Jotta'})).text();
    assert.ok(post.includes(`<p>POST|/blog/post.php|${path.join(real,'blog','post.php')}|x=1&y=2|200||${path.join(real,'blog')}|name=Jotta</p>`),post);
    const redirect=await fetch(new URL('/redirect.php',url),{redirect:'manual'});
    assert.equal(redirect.status,302);assert.equal(redirect.headers.get('location'),'/');
    const api=await fetch(new URL('/api.php',url));
    assert.equal(api.status,201);assert.equal(api.headers.get('content-type'),'application/json');
    assert.deepEqual(api.headers.getSetCookie(),['a=1','b=2']);
    assert.equal(await api.text(),'{"ok":true}');
    assert.equal((await fetch(new URL('/missing.php',url))).status,404);
    assert.equal((await fetch(new URL('/index.html',url),{method:'POST'})).status,405);
  }finally{
    if(child.exitCode===null&&child.signalCode===null){child.kill();await once(child,'exit');}await fs.rm(temp,{recursive:true,force:true});
  }
});
