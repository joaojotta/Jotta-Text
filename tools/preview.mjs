// Local static preview with private editor-buffer updates over stdin.
import http from 'node:http';
import fs from 'node:fs/promises';
import path from 'node:path';
import crypto from 'node:crypto';
import {spawn} from 'node:child_process';
import readline from 'node:readline';

const [project,entry='index.html',browserHelper,mode]=process.argv.slice(2);
if(!project)throw new Error('A project folder is required');
const root=await fs.realpath(project);
const port=Number(process.env.LITEFRONT_PREVIEW_PORT ?? 8765);
if(!Number.isInteger(port)||port<0||port>65535)throw new Error('Invalid preview port');
const inside=name=>name===root||name.startsWith(root+path.sep);
const mime={'.html':'text/html','.htm':'text/html','.xhtml':'text/html','.css':'text/css','.js':'text/javascript','.mjs':'text/javascript','.cjs':'text/javascript','.json':'application/json','.svg':'image/svg+xml','.png':'image/png','.jpg':'image/jpeg','.jpeg':'image/jpeg','.gif':'image/gif','.webp':'image/webp','.ico':'image/x-icon','.woff':'font/woff','.woff2':'font/woff2','.txt':'text/plain'};
const editable=new Set(['.html','.htm','.xhtml','.css','.js','.mjs','.cjs','.json','.svg','.txt']);
let diskVersion='initial',bufferVersion=0;
let overlays=new Map();
const clients=new Set();
const phpChildren=new Set();
const version=()=>`${diskVersion}:${bufferVersion}`;
function announce(){for(const client of clients)client.write(`data: ${version()}\n\n`);}
let initialBuffers;
const initial=new Promise(resolve=>{initialBuffers=resolve;});
if(mode==='--editor'){
  const input=readline.createInterface({input:process.stdin,crlfDelay:Infinity});
  input.on('line',line=>{
    try{
      const data=JSON.parse(line);
      if(!data.files||typeof data.files!=='object'||(Array.isArray(data.files)&&data.files.length))return;
      const next=new Map();
      for(const [relative,contents]of Object.entries(data.files)){
        const name=path.resolve(root,relative);
        if(typeof contents==='string'&&inside(name)&&editable.has(path.extname(name).toLowerCase()))next.set(name,contents);
      }
      if(next.size!==overlays.size||[...next].some(([name,text])=>overlays.get(name)!==text)){
        overlays=next;bufferVersion++;announce();
      }
      initialBuffers();
      if(Number.isSafeInteger(data.revision))console.log(JSON.stringify({applied:data.revision}));
    }catch{ /* An interrupted or malformed editor message keeps the last complete snapshot. */ }
  });
  input.on('close',()=>{initialBuffers();stop();});
}
async function updateVersion(){
  const hashes=[];
  async function walk(dir){
    for(const entry of await fs.readdir(dir,{withFileTypes:true})){
      if(['node_modules','.git','.flatpak-builder','vendor','dist'].includes(entry.name))continue;
      const name=path.join(dir,entry.name);
      if(entry.isSymbolicLink())continue;
      if(entry.isDirectory())await walk(name);
      else{const stat=await fs.stat(name);hashes.push(`${name}:${stat.mtimeMs}:${stat.size}`);}
    }
  }
  try{
    await walk(root);
    const next=crypto.createHash('sha256').update(hashes.sort().join('\0')).digest('hex');
    if(next!==diskVersion){diskVersion=next;announce();}
  }catch{}
}
function reload(responseVersion){
  return `<script data-litefront-reload>(()=>{const current=${JSON.stringify(responseVersion)};const changed=v=>{if(v!==current)location.reload()};if(window.EventSource){const events=new EventSource('/__litefront_events');events.onmessage=e=>changed(e.data)}else{setInterval(async()=>{try{const r=await fetch('/__litefront_status',{cache:'no-store'});if(r.ok)changed(await r.text())}catch{}},250)}})();</script>`;
}
// Resolve existing ancestors for new named buffers, while refusing symlink escapes.
async function canonical(name){
  try{return await fs.realpath(name);}catch(error){
    if(error.code!=='ENOENT')throw error;
    const parent=path.dirname(name);
    if(parent===name)throw error;
    return path.join(await canonical(parent),path.basename(name));
  }
}
// PHP runs through the system's php-cgi; the source itself is never served.
// Unsaved PHP buffers are not executed: PHP reads scripts and includes from disk.
const phpRuntime=process.env.LITEFRONT_PHP_CGI||'php-cgi';
function runPHP(req,res,url,requested,name,send){
  const scriptName='/'+path.relative(root,requested).split(path.sep).join('/');
  const env={};
  // Inherited HTTP_* variables would be mistaken for request headers (httpoxy).
  for(const [key,value]of Object.entries(process.env))if(!key.startsWith('HTTP_'))env[key]=value;
  Object.assign(env,{GATEWAY_INTERFACE:'CGI/1.1',SERVER_SOFTWARE:'Jotta Text preview',SERVER_PROTOCOL:'HTTP/'+req.httpVersion,
    SERVER_NAME:'127.0.0.1',SERVER_ADDR:'127.0.0.1',SERVER_PORT:String(server.address().port),REMOTE_ADDR:req.socket.remoteAddress||'127.0.0.1',
    REQUEST_METHOD:req.method,REQUEST_URI:req.url,QUERY_STRING:url.search.slice(1),DOCUMENT_ROOT:root,
    SCRIPT_NAME:scriptName,PHP_SELF:scriptName,SCRIPT_FILENAME:name,REDIRECT_STATUS:'200'});
  for(const [header,value]of Object.entries(req.headers)){
    const key=header.toUpperCase().replace(/-/g,'_');
    if(key==='CONTENT_TYPE'||key==='CONTENT_LENGTH')env[key]=String(value);
    else if(key!=='PROXY')env['HTTP_'+key]=Array.isArray(value)?value.join(', '):String(value);
  }
  const responseVersion=version();
  const child=spawn(phpRuntime,[],{cwd:path.dirname(name),env,stdio:['pipe','pipe','pipe'],windowsHide:true});
  phpChildren.add(child);
  const stdout=[],stderr=[];let failed=false;
  const timer=setTimeout(()=>{failed=true;child.kill();send(504,'PHP took longer than 30 seconds');},30000);
  child.stdout.on('data',chunk=>stdout.push(chunk));
  child.stderr.on('data',chunk=>stderr.push(chunk));
  child.stdin.on('error',()=>{});
  child.on('error',error=>{
    clearTimeout(timer);if(failed)return;failed=true;
    send(error.code==='ENOENT'?503:500,error.code==='ENOENT'?'PHP preview needs php-cgi. Install PHP (with php-cgi) or set LITEFRONT_PHP_CGI.':'Could not start PHP');
  });
  req.pipe(child.stdin);
  child.on('close',code=>{
    phpChildren.delete(child);
    clearTimeout(timer);if(failed)return;
    const output=Buffer.concat(stdout);
    if(!output.length)return send(500,Buffer.concat(stderr).toString()||`php-cgi exited with code ${code}`);
    let split=output.indexOf('\r\n\r\n'),gap=4;
    const lf=output.indexOf('\n\n');
    if(lf!==-1&&(split===-1||lf<split)){split=lf;gap=2;}
    const head=split===-1?'':output.subarray(0,split).toString('latin1');
    let body=split===-1?output:output.subarray(split+gap);
    let status=200,statusText;const headers={};
    for(const line of head.split(/\r?\n/)){
      const colon=line.indexOf(':');if(colon<1)continue;
      const key=line.slice(0,colon).trim(),value=line.slice(colon+1).trim(),lower=key.toLowerCase();
      if(lower==='status'){status=Number.parseInt(value,10)||200;statusText=value.replace(/^\d+\s*/,'')||undefined;}
      else if(lower==='content-length')continue;
      else if(lower==='set-cookie')(headers[key]??=[]).push(value);
      else headers[key]=value;
    }
    if(!head.match(/^status:/im)&&Object.keys(headers).some(key=>key.toLowerCase()==='location'))status=302;
    const typeKey=Object.keys(headers).find(key=>key.toLowerCase()==='content-type');
    if(!typeKey)headers['Content-Type']='text/html; charset=UTF-8';
    if(/^text\/html/i.test(headers[typeKey||'Content-Type']))body=Buffer.concat([body,Buffer.from(reload(responseVersion))]);
    headers['Cache-Control']??='no-store';headers['Content-Length']=body.length;
    res.writeHead(status,statusText,headers);
    res.end(req.method==='HEAD'?undefined:body);
  });
}
const exists=name=>fs.stat(name).then(stat=>stat.isFile(),()=>false);
const server=http.createServer(async(req,res)=>{
  const send=(status,text)=>{if(res.headersSent)return res.end();res.writeHead(status,{'Content-Type':'text/plain','Cache-Control':'no-store'});res.end(text);};
  if(!['GET','HEAD','POST'].includes(req.method))return send(405,'Method not allowed');
  try{
    const url=new URL(req.url,'http://127.0.0.1');
    if(url.pathname==='/__litefront_status')return send(200,version());
    if(url.pathname==='/__litefront_events'){
      if(req.method!=='GET')return send(405,'Method not allowed');
      res.writeHead(200,{'Content-Type':'text/event-stream','Cache-Control':'no-store','Connection':'keep-alive'});
      clients.add(res);res.write(`data: ${version()}\n\n`);
      res.on('close',()=>clients.delete(res));return;
    }
    let requested=path.resolve(root,'.'+decodeURIComponent(url.pathname));
    if(!inside(requested))return send(403,'Outside project');
    let name=await canonical(requested);
    if(!inside(name))return send(403,'Outside project');
    const stat=await fs.stat(name).catch(error=>{if(error.code==='ENOENT')return null;throw error;});
    if(stat?.isDirectory()){
      const index=!overlays.has(path.join(requested,'index.html'))&&!await exists(path.join(name,'index.html'))&&await exists(path.join(name,'index.php'))?'index.php':'index.html';
      requested=path.join(requested,index);name=await canonical(path.join(name,index));
    }
    if(!inside(name))return send(403,'Outside project');
    if(path.extname(name).toLowerCase()==='.php'){
      if(!await exists(name))return send(404,'Cannot serve this file');
      return runPHP(req,res,url,requested,name,send);
    }
    if(req.method==='POST')return send(405,'Method not allowed');
    const type=mime[path.extname(name).toLowerCase()]||'application/octet-stream';
    const responseVersion=version();
    const buffer=overlays.get(requested)??overlays.get(name);
    let bytes=buffer!==undefined?Buffer.from(buffer):await fs.readFile(name);
    if(type==='text/html')bytes=Buffer.from(bytes.toString('utf8')+reload(responseVersion));
    res.writeHead(200,{'Content-Type':type,'Cache-Control':'no-store','Content-Length':bytes.length});
    res.end(req.method==='HEAD'?undefined:bytes);
  }catch(error){send(error.code==='ENOENT'?404:400,'Cannot serve this file');}
});
server.on('error',error=>{console.error(error.message);process.exit(1);});
let polling;
async function poll(){await updateVersion();polling=setTimeout(poll,850);polling.unref();}
await updateVersion();
if(mode==='--editor')await initial;
server.listen(port,'127.0.0.1',()=>{
  const url='http://127.0.0.1:'+server.address().port+'/'+entry.split('/').map(encodeURIComponent).join('/');
  console.log(url);
  if(browserHelper){const child=spawn(browserHelper,['uri',url],{stdio:'ignore'});child.on('error',()=>{});child.unref();}
});
polling=setTimeout(poll,850);polling.unref();
function stop(){
  clearTimeout(polling);
  for(const child of phpChildren)child.kill();
  for(const client of clients)client.end();
  server.close(()=>process.exit(0));server.closeAllConnections();
}
for(const signal of ['SIGTERM','SIGINT'])process.on(signal,stop);
