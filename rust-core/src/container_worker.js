
'use strict';
const fs=require('node:fs'), vm=require('node:vm'), path=require('node:path').posix;
const limits=fs.readFileSync('/proc/self/limits','utf8');
const status=fs.readFileSync('/proc/self/status','utf8');
const checks={'Max cpu time':4,'Max open files':64,'Max processes':16,
              'Max address space':805306368,'Max file size':0,'Max core file size':0};
function safe() {
 if (process.getuid()!==65534 || !process.version.startsWith('v24.') ||
     !(/^NoNewPrivs:\s+1$/m.test(status) && /^Seccomp:\s+2$/m.test(status) &&
       /^CapEff:\s+0+$/m.test(status))) return false;
 for(const [name,n] of Object.entries(checks)){
   const line=limits.split('\n').find(l=>l.startsWith(name));
   if(!line || !line.slice(name.length).trim().split(/\s+/).slice(0,2).every(x=>x===String(n))) return false;
 }
 return !process.permission.has('child') && !process.permission.has('worker') &&
        !process.permission.has('fs.write','/') && !process.permission.has('fs.read','/etc/passwd');
}
if(!safe()) process.exit(78);
const query=JSON.parse(fs.readFileSync(0,'utf8'));
const send=x=>process.stdout.write(JSON.stringify(x));
async function run() {
 if(query.op==='probe')return {version:process.version,limits:checks,uid:process.getuid(),seccomp:true};
 const context=vm.createContext(Object.create(null),{codeGeneration:{strings:false,wasm:false}});
 const modules=new Map();
 for (const [name,source] of Object.entries(query.files)){
   if(/\.m?js$/.test(name))
     modules.set(name,new vm.SourceTextModule(source,{identifier:name,context}));
 }
 function link(specifier,from){
   if(!/^\.{1,2}\//.test(specifier))throw Error();
   const key=path.normalize(path.join(path.dirname(from.identifier),specifier));
   if(!modules.has(key))throw Error();
   return modules.get(key);
 }
 for(const mod of modules.values()) if(mod.status==='unlinked') await mod.link(link);
 if(query.op==='link')return {value:true};
 const entry=modules.get(query.file);
 await entry.evaluate({timeout:400});
 const fn=entry.namespace[query.name];
 if(typeof fn!=='function')throw Error();
 const args=vm.runInContext('('+JSON.stringify(query.args)+')',context,{timeout:100});
 const value=await fn(...args);
 if(value===undefined)throw Error();
 return {value};
}
run().then(send).catch(()=>send({failed:true}));
