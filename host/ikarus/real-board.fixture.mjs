// Starts the real board program with its own folder, and a stand-in for the private network in front of it.
import assert from 'node:assert/strict';
import {execFileSync, spawn} from 'node:child_process';
import {once} from 'node:events';
import {existsSync} from 'node:fs';
import {mkdtemp, realpath, rm, writeFile} from 'node:fs/promises';
import http from 'node:http';
import {createServer} from 'node:net';
import {join} from 'node:path';
import {setTimeout as delay} from 'node:timers/promises';
import {slop as program} from '../../fixtures/ikarus/viewer.mjs';
import {startIkarus} from './decisions-board.fixture.mjs';

export const RUN = 'run_0000000000f1';

export async function startBoard(t, withProxy = false, page = {}, more = '') {
  const dir = await realpath(await mkdtemp('/tmp/board-'));
  const ikarus = await startIkarus(page);
  const uid = String(process.getuid());
  const remote = withProxy ? {
    store:join(dir,'board.sqlite'), agent_socket:join(dir,'agent.sock'), web_socket:join(dir,'web.sock'),
    tailscale_socket:join(dir,'whois.sock'), agent_user:uid, web_user:uid,
    operator:'operator@example.test', operator_device_id:'mac-device', operator_phone_device_id:'phone-device',
    origin:'https://board.invalid', ikarus_origins:`${ikarus.origin} ${more}`.trim()
  } : null;
  // Keep the agent socket under the Unix path length limit even in a deep checkout.

  const probe = createServer().listen(0, '127.0.0.1');
  await once(probe, 'listening');
  const {port} = probe.address();
  await new Promise(resolve => probe.close(resolve));
  const local = join(dir, 'board.json'), relay = join(dir, 'relay.json'), socket = remote?.agent_socket ?? join(dir, 'slopmeister/board/agent.sock');

  await writeFile(local, JSON.stringify(remote ?? {port, ikarus_origins:`${ikarus.origin} ${more}`.trim()}), {mode: 0o600});
  await writeFile(relay, JSON.stringify({agent_socket: socket}), {mode: 0o600});
  const board = spawn(program, ['serve','board',...(remote ? [] : ['--local']),'--config',local], {env: {HOME:dir,PATH:dir,XDG_STATE_HOME:dir}, stdio:'inherit'});
  const stopped = once(board, 'exit');
  t.after(async () => { if (board.exitCode === null && !board.signalCode) board.kill(); await stopped; });
  for (let i=0; i<200 && !existsSync(socket) && board.exitCode === null; i++) await delay(25);
  assert.ok(existsSync(socket));
  const call = (op, data) => JSON.parse(execFileSync(program, ['serve','board-request','--config',relay],
    {input:JSON.stringify({op,run:RUN,...data})+'\n', encoding:'utf8'}));

  t.after(async () => {await ikarus.stop(); await rm(dir,{recursive:true});});
  return {ikarus,call,remote,origin:'http://127.0.0.1:'+port};
}

// Stands in for Tailscale Serve and its daemon. `peer.mode` says who calls.
export async function operatorProxy(t, remote) {
  const peer = {mode: 'mac'};
  // Only the two synthetic peers may supply forwarded identity and device information.
  const whois = http.createServer((req,res) => {
    const addr = new URL(req.url,'http://localhost').searchParams.get('addr');
    const StableID = peer.mode === 'mac' ? 'mac-device' : peer.mode === 'phone' ? 'phone-device' : 'other-device';
    res.end(JSON.stringify({Node:{StableID,Addresses:[addr+'/32']}}));
  }).listen(remote.tailscale_socket);
  await once(whois,'listening');
  const proxy = http.createServer((req,res) => {
    const headers = {host:'localhost','x-forwarded-for':peer.mode==='mac'?'100.64.0.1':'100.64.0.2'};
    for (const name of ['origin','content-type','content-length']) if (req.headers[name]) headers[name] = req.headers[name];
    if (peer.mode==='other-login') headers['tailscale-user-login']='other@example.test';
    if (peer.mode==='phone'||peer.mode==='funnel') headers['tailscale-user-login']=remote.operator;
    if (peer.mode==='funnel') headers['tailscale-funnel-request']='?1';
    const upstream = http.request({socketPath:remote.web_socket,method:req.method,path:req.url,headers}, response => {
      res.writeHead(response.statusCode,response.headers);
      response.pipe(res);
    });
    upstream.on('error',e=>res.destroy(e));
    // Send small forms and end() together. A fast 403 can close the socket before a separate final write.
    if (Number(headers['content-length']) <= 16384) upstream.cork();
    req.pipe(upstream);
  }).listen(0,'127.0.0.1');
  await once(proxy,'listening');
  t.after(()=>{proxy.close();whois.close();});
  return {origin: 'http://127.0.0.1:'+proxy.address().port, peer};
}
