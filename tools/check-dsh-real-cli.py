#!/usr/bin/env python3
"""Exercise real LoreTrail v0.6.0 and DSH SDK using strictly synthetic demo data.

The temporary Cordis probe invokes the actual DSH tool registry directly (no
model request). Each run installs/removes the bundle inside a disposable HOME
and DSH_HOME, and uses an explicit temporary LoreTrail data directory. POSIX
only; this is not a desktop GUI acceptance or release packaging test.
"""
import argparse, json, os, pathlib, re, shutil, signal, subprocess, tempfile, time
repo = pathlib.Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--loretrail-cli', required=True, help='trusted real loretrail-cli v0.6.0 executable')
parser.add_argument('--dsh', default='dsh', help='DSH executable for 0.3.0-rc.4/rc.5 or 0.4.0-rc.1/rc.2')
parser.add_argument('--bundle-spec', help='optional reviewed github:clickyotter/loretrail#<full commit SHA> rather than local tarball')
args = parser.parse_args()
if args.bundle_spec and not re.fullmatch(r"github:clickyotter/loretrail#[0-9a-f]{40}", args.bundle_spec):
    parser.error("GitHub verification requires a full pinned LoreTrail commit SHA.")
if os.name != 'posix':
    parser.error('This SDK smoke harness requires a POSIX host.')
cli_path = shutil.which(args.loretrail_cli)
dsh_path = shutil.which(args.dsh)
if not cli_path or not dsh_path:
    parser.error('Both executable paths must resolve.')
cli = str(pathlib.Path(cli_path).absolute())
dsh = str(pathlib.Path(dsh_path).absolute())
if pathlib.Path(cli).name != 'loretrail-cli':
    parser.error('Use the actual loretrail-cli binary, not a shell or wrapper.')
PROBE = r'''
import fs from 'node:fs';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
export const name='loretrail-real-probe';
export const inject=['mcpManager','tools','skills'];
const dir=path.dirname(fileURLToPath(import.meta.url));
export function apply(ctx) {
  let busy=false, seen=0;
  const input=path.join(dir,'request.json'),output=path.join(dir,'response.json');
  const timer=setInterval(async()=>{
    if(busy || !fs.existsSync(input))return;
    let req;
    try {req=JSON.parse(fs.readFileSync(input,'utf8'));} catch {return;}
    if(req.seq<=seen)return;
    busy=true;
    try {
      const available=ctx.tools.getAll().map(t=>t.name).filter(n=>n.startsWith('mcp__loretrail__'));
      if(req.wait && !available.includes('mcp__loretrail__loretrail_status'))return;
      const results=[];
      for(const [name,args] of req.calls){
        // Only the 0.4 fixture asks for the native multi-directory registry.
        if(name==='workspace-fixture'){
          const first=path.join(dir,'folder-a'),second=path.join(dir,'folder-b');
          fs.mkdirSync(first,{recursive:true});fs.mkdirSync(second,{recursive:true});
          const ws=await ctx.workspaceRegistry.create(first,'synthetic test workspace');
          const dirs=[first,second].map(path=>({kind:'dir',path}));
          const written=await ctx.workspaceRegistry.environments.setResources(ws.defaultEnvironmentId,args.reverse?[...dirs].reverse():dirs);
          results.push({name,resources:written.resources,main:ctx.workspaceRegistry.environments.mainDirectory(ws.defaultEnvironmentId)});continue;
        }
        const res=await ctx.tools.execute({calls:[{type:'tool-call',id:'call-'+req.seq+'-'+results.length,name:name==='skill'?'skill':'mcp__loretrail__'+name,arguments:JSON.stringify(args)}],signal:AbortSignal.timeout(12000)});
        results.push({name,result:res.results[0].result});
      }
      fs.writeFileSync(output+'.part',JSON.stringify({seq:req.seq,available,manager:ctx.mcpManager.list(),setupSkills:(await ctx.skills.list()).filter(s=>s.name==='loretrail-setup'),results}));
      fs.renameSync(output+'.part',output);seen=req.seq;
    } catch(e){
      fs.writeFileSync(output+'.part',JSON.stringify({seq:req.seq,error:String(e)}));fs.renameSync(output+'.part',output);seen=req.seq;
    } finally {busy=false;}
  },150);
  ctx.on('dispose',()=>clearInterval(timer));
}
'''
with tempfile.TemporaryDirectory(prefix='loretrail-real-check-') as tmp:
 r=pathlib.Path(tmp);(r/'home').mkdir(); (r/'probe.mjs').write_text(PROBE)
 base=r/'demo data'; profile=r/'dshhome'/'profiles'/'sdk'; grant=r/'fragment.json'
 env=os.environ|{'HOME':str(r/'home'),'DSH_HOME':str(r/'dshhome'),'DSH_TELEMETRY_DISABLED':'1',
                 **{f'XDG_{kind.upper()}_HOME':str(r/'home'/kind) for kind in ('data','cache','config','state')}}
 safe={k:env[k] for k in ('PATH','HOME','DSH_HOME','LANG','LC_ALL','TZ','DSH_TELEMETRY_DISABLED',
                          'XDG_DATA_HOME','XDG_CACHE_HOME','XDG_CONFIG_HOME','XDG_STATE_HOME') if k in env}
 def run(*args, env=env, cwd=repo):
  p=subprocess.run(args,env=env,cwd=cwd,capture_output=True,text=True,timeout=180)
  if p.returncode: raise RuntimeError(f'{args[0]} {args[1:3]} returned {p.returncode}: {p.stderr[-2000:]}')
  return p.stdout
 def lr(*args): return json.loads(run(cli,'--data-dir',str(base),*args,env=safe,cwd=r))
 dsh_version=run(dsh,'--version',env=safe).strip(); cli_version=run(cli,'--version',env=safe).strip()
 assert dsh_version in ('0.3.0-rc.4','0.3.0-rc.5','0.4.0-rc.1', '0.4.0-rc.2'),dsh_version
 assert cli_version=='loretrail-cli 0.6.0',cli_version
 print('versions',dsh_version,cli_version,flush=True)
 if dsh_version in ('0.4.0-rc.1','0.4.0-rc.2'):
  (r/'probe.mjs').write_text(PROBE.replace("'mcpManager','tools','skills'","'mcpManager','tools','skills','workspaceRegistry'"))
 # Real binary creates the synthetic demo. Adopt exactly one synthetic decision.
 recall=lr('recall','上传 403','--sessions'); print('synthetic hits',len(recall['items']),flush=True)
 ref=recall['items'][0]['reference']; asset=lr('knowledge','adopt',ref,'decision','synthetic 403 decision marker')
 aid=asset['id']; other=lr('--project','阅读器','recall','阅读器','--sessions')['items'][0]['reference']; foreign=lr('--project','阅读器','knowledge','adopt',other,'decision','synthetic other-project marker')['id']; assert lr('status','dsh')['access']['authorized'] is False
 packed=json.loads(run('npm','pack','--ignore-scripts','--pack-destination',str(r),'--json'))[0]
 assert {'integrations/dsh/AGENTS.md','integrations/dsh/setup.js','cordis.patch.yml'} <= {f['path'] for f in packed['files']}
 run(dsh,'plugin','--profile','sdk','add',args.bundle_spec or str(r/packed['filename']))
 cfg={'enabled':True,'executable':cli,'domain':'demo','project':'上传服务','dataDir':str(base)}
 orig=(profile/'cordis.patch.yml').read_text()
 probe={'insert':[{'id':'loretrail-real-probe','name':str(r/'probe.mjs')}]}
 probe_row=json.dumps(probe)
 def write_patch(enabled):
  # Synthetic, user-approved profile edit: leave the unrelated probe row and its comment unchanged.
  own_row='' if enabled is None else ',\n  '+json.dumps({'id':'loretrail-knowledge','config':cfg|{'enabled':enabled}})
  (profile/'cordis.patch.yml').write_text('# Unrelated synthetic probe stays unchanged.\n[\n  '+probe_row+own_row+'\n]\n')
 def boot(enabled):
  write_patch(enabled); (r/'request.json').unlink(missing_ok=True); (r/'response.json').unlink(missing_ok=True)
  out=(r/'out').open('wb'); err=(r/'err').open('wb')
  p=subprocess.Popen([dsh,'--profile','sdk'],env=safe,cwd=r,stdin=subprocess.PIPE,stdout=out,stderr=err,start_new_session=True)
  return p,out,err
 def shutdown(p,out,err):
  try:
   if p.poll() is None:
    p.stdin.write(b'{"jsonrpc":"2.0","id":1,"method":"shutdown","params":{}}\n');p.stdin.flush();assert p.wait(timeout=20)==0
   else: raise RuntimeError((r/'err').read_text()[-2000:])
  finally:
   if p.poll() is None: os.killpg(p.pid,signal.SIGKILL);p.wait()
   out.close();err.close()
  assert json.loads((r/'out').read_text().strip().splitlines()[-1])['id']==1
 def req(p,seq,calls,wait=True):
  f=r/'request.json';temp=r/'request.part';temp.write_text(json.dumps({'seq':seq,'calls':calls,'wait':wait}));temp.rename(f)
  deadline=time.monotonic()+45
  while time.monotonic()<deadline:
   if p.poll() is not None:raise RuntimeError((r/'err').read_text()[-3000:])
   if (r/'response.json').exists():
    data=json.loads((r/'response.json').read_text())
    if data.get('seq')==seq:
     if 'error' in data: raise RuntimeError(str(data))
     return data
   time.sleep(.2)
  raise RuntimeError('host tool probe timed out '+(r/'err').read_text()[-3000:])
 def payload(row):
  result=row['result']; assert not result['isError'],result
  return json.loads(next(c['text'] for c in result['content'] if c['type']=='text'))
 def checkerr(row): assert row['result']['isError'],row
 p,out,err=boot(None)
 try:
  time.sleep(10)
  before=(profile/'cordis.patch.yml').read_bytes()
  guide=req(p,1,[['skill',{'name':'loretrail-setup'}]],False)
  assert not guide['available'] and not any(x['name']=='loretrail' for x in guide['manager'])
  assert len(guide['setupSkills'])==1 and guide['setupSkills'][0]['invocation']=={'modelInvocable':True,'userInvocable':True}
  skill=guide['results'][0]['result']; assert not skill['isError'],skill
  body=skill['value']['content']; canonical=(repo/'integrations/dsh/AGENTS.md').read_text()
  assert body.startswith(canonical) and json.dumps(str(profile/'cordis.patch.yml')) in body and '"profile": "sdk"' in body
  assert 'Do not run `connect`' in body and '<skill_instructions>' in skill['content'][0]['text']
  assert (profile/'cordis.patch.yml').read_bytes()==before and lr('status','dsh')['access']['authorized'] is False
  print('setup: installed AGENTS discovered and loaded through native skill tool while MCP idle; no config or grant changed',flush=True)
 finally: shutdown(p,out,err)
 p,out,err=boot(True)
 try:
  assert probe_row in (profile/'cordis.patch.yml').read_text() and '# Unrelated synthetic probe stays unchanged.' in (profile/'cordis.patch.yml').read_text()
  a=req(p,1,[['loretrail_status',{}],['search_knowledge',{'query':'403'}]])
  print('registered tools',a['available'],flush=True)
  assert set(a['available'])=={'mcp__loretrail__'+x for x in ('loretrail_status','search_knowledge','get_evidence','search_sessions')}
  status=payload(a['results'][0]);assert status['authorized'] is False;checkerr(a['results'][1]);print('locked: default grant absent, knowledge denied',flush=True)
 finally: shutdown(p,out,err)
 # Now exercise the normal assisted flow in the required order, with a human-test grant.
 write_patch(None); before=(profile/'cordis.patch.yml').read_bytes()
 lr('connect','dsh','--config',str(grant),'--minutes','30')
 check=lr('harness','check','dsh');assert check['access']['authorized'] and not check['access']['sessions'] and not check['access']['quotes']
 assert (profile/'cordis.patch.yml').read_bytes()==before;print('human-test grant verified by read-only CLI check before the approved profile edit',flush=True)
 p,out,err=boot(True)
 try:
  assert probe_row in (profile/'cordis.patch.yml').read_text()
  b=req(p,2,[['loretrail_status',{}],['search_knowledge',{'query':'403'}],['get_evidence',{'asset_id':aid}],['search_sessions',{'query':'403'}],['search_knowledge',{'query':'403','project':'阅读器'}],['get_evidence',{'asset_id':foreign}]])
  status=payload(b['results'][0]);assert status['authorized'] and not status['sessions'] and not status['quotes'] and status['project']=='上传服务'
  hits=payload(b['results'][1]);assert len(hits)==1 and hits[0]['asset_id']==aid and hits[0]['body']=='synthetic 403 decision marker'
  ev=payload(b['results'][2]);assert ev['reference']==ref and 'quote' not in ev;checkerr(b['results'][3]);checkerr(b['results'][4]);checkerr(b['results'][5]);print('scoped: real accepted knowledge, evidence reference, raw sessions/quote/cross-project blocked',flush=True)
  if dsh_version in ('0.4.0-rc.1','0.4.0-rc.2'):
   for seq, reverse in [(10,False),(11,True)]:
    folders=req(p,seq,[['workspace-fixture',{'reverse':reverse}],['loretrail_status',{}],['search_knowledge',{'query':'403'}],['get_evidence',{'asset_id':foreign}]])
    actual=folders['results'][0]; expected=[str(r.resolve()/'folder-a'),str(r.resolve()/'folder-b')]
    if reverse: expected.reverse()
    assert [entry['path'] for entry in actual['resources']]==expected and actual['main']==expected[0]
    scoped=payload(folders['results'][1]); assert scoped['project']=='上传服务' and scoped['authorized']
    assert payload(folders['results'][2])[0]['asset_id']==aid; checkerr(folders['results'][3])
    assert probe_row in (profile/'cordis.patch.yml').read_text()
    print('multi-folder:',actual['main'].split('/')[-1],'is main; explicit LoreTrail project and cross-project denial unchanged',flush=True)
  lr('connect','dsh','--config',str(grant),'--minutes','30','--sessions','--quotes')
  c=req(p,12,[['loretrail_status',{}],['search_sessions',{'query':'上传 403'}],['get_evidence',{'asset_id':aid}]])
  status=payload(c['results'][0]);assert status['sessions'] and status['quotes'];assert len(payload(c['results'][1]))>=1;assert 'quote' in payload(c['results'][2]);print('explicit optional grants: real session search and evidence quote enabled',flush=True)
  lr('disconnect','dsh');d=req(p,13,[['loretrail_status',{}],['search_knowledge',{'query':'403'}]])
  assert payload(d['results'][0])['authorized'] is False;checkerr(d['results'][1]);print('revoked: existing DSH process cannot read knowledge',flush=True)
 finally: shutdown(p,out,err)
 p,out,err=boot(False)
 try:
  time.sleep(12);e=req(p,1,[],False);assert not e['available'];assert not any(x['name']=='loretrail' for x in e['manager']);print('disabled: native server and tool names absent',flush=True)
 finally: shutdown(p,out,err)
 (profile/'cordis.patch.yml').write_text(orig)
 run(dsh,'plugin','--profile','sdk','remove','dsh-plugin-loretrail')
 assert 'dsh-plugin-loretrail' not in json.loads((profile/'package.json').read_text())['dsh']['profile']['bundles']
 p,out,err=boot(None)
 try:
  time.sleep(10);gone=req(p,1,[['skill',{'name':'loretrail-setup'}]],False)
  assert not gone['setupSkills'] and not gone['available']; checkerr(gone['results'][0]); print('uninstall: setup skill and MCP tools withdrawn',flush=True)
 finally: shutdown(p,out,err)
 print('uninstall and shutdown: PASS; real cloud integration complete',flush=True)
