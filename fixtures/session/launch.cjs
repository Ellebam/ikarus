// A local Orca peer. Terminal creation records the same IDs in both views.
const fs = require('node:fs')
const path = require('node:path')
const {execFileSync} = require('node:child_process')
const {TEST_WS:ws, TEST_OWNER:owner, PLOT_SESSION_STATE_DIR:base, CODEX_HOME:codex} = process.env
const key = process.argv.slice(2,4).join(' ')
// TEST_TAB names the tab that this app opens. Then it lists no tab of another app.
const handle = process.env.TEST_TAB || (owner ? 'term_proof' : 'term_fixture')
const session = '00000000-0000-4000-8000-00000000000' + (owner ? 2 : process.env.TEST_SESSION || 1)
const live = base+'/live'
// A test writes the row of a tab that has another handle by now.
// TEST_PANE names its tab and leaf, which stay when the app gives it another handle.
const [tabId,leafId] = (process.env.TEST_PANE || '').split(':')
const tab = () => ({handle,...leafId && {tabId,leafId},...JSON.parse(fs.readFileSync(live,'utf8') || '{}')})
const open = () => fs.existsSync(live) && (!process.env.TEST_TAB || tab().handle === handle)
// What Orca says otherwise about the tab or its screen, after this word in TEST_FIELD.
const said = word => (process.env.TEST_FIELD || '').startsWith(word) ? JSON.parse(process.env.TEST_FIELD.slice(word.length)) : {}
const bot = process.env.TEST_BOT || 'sample'
const name = path.basename(ws)
fs.appendFileSync(base+'/calls',key+'\n')
// The launcher dies in the middle of this call.
if (process.env.TEST_KILL === key) process.kill(process.ppid,'SIGKILL')
// The codes of the first and the later status calls. An empty one is a computer that answers.
const codes = (process.env.TEST_AWAY || '').split(',')
const asked = base+'/asked-status'
let result = {}
switch (key) {
  case 'orchestration send':
    fs.appendFileSync(base+'/sent',process.argv[process.argv.indexOf('--to')+1]+'\n')
    result = {messageId:'msg_test',requestId:'req_test'}; break
  case 'status --environment': {
    const code = fs.existsSync(asked) ? codes.at(-1) : codes[0]
    if (codes.length > 1) fs.writeFileSync(asked,code)
    if (code) {
      console.log(JSON.stringify({ok:false,error:{code,message:code}}))
      process.exit(1)
    }
    break
  }
  case 'bot list': {
    // The list says the same as the last status call.
    const away = fs.existsSync(asked) ? fs.readFileSync(asked,'utf8') : codes[0]
    result = {bots:['sample','other','third'].map(name=>({name,id:name+'-id'}))}
    for (const [name,on] of [['away','control'],['sample','control'],['near','worker'],['lost','elsewhere']]) result.bots.push({name,id:name+'-id',server:{name:on,on}})
    // Orca asks each computer, so the bots of one that does not answer are missing.
    if (away) result.bots = result.bots.filter(b => b.server?.on !== 'control')
    // Orca names each computer that did not answer. It leaves `clients` out when no paired computer is connected.
    // Without a look at the other computers the reply has neither of them.
    if (!process.env.TEST_NO_CLIENTS) result.unreachable = away ? [{name:'control'}] : []
    if (process.env.TEST_CLIENT) result.clients = [{name:'Control',onClient:'c1',bots:[{name:process.env.TEST_CLIENT,id:'x'}],moreBots:process.env.TEST_CLIENT === 'more'}]
    Object.assign(result,JSON.parse(process.env.TEST_BOT_LIST || '{}'))
    break
  }
  case 'bot chats': result = {bot,chats:[{self:true,id:process.env.ORCA_AGENT_SESSION_ID || 'chat',home:true}]}; break
  case 'account list':
    if (process.env.TEST_ACCOUNT) result = {activeAccountId:'new',accounts:[{id:'new',home:process.env.TEST_ACCOUNT}]}
    break
  case 'repo list': result = {repos:[]}; break
  case 'repo add':
    if (process.env.TEST_ORCA_ADD_FAIL) {
      console.log(JSON.stringify({ok: false, error: {code: 'execution_failed'}}))
      process.exit(1)
    }
    break
  case 'terminal list':
    if (process.env.TEST_ORCA_CLOSED_FAIL && !fs.existsSync(live)) {
      console.log(JSON.stringify({ok: false, error: {code: 'execution_failed'}}))
      process.exit(1)
    }
    result = {truncated:false,terminals:[]}
    if (open()) result.terminals.push({title:'worker',worktreePath:ws,...tab()})
    if (owner) result.terminals.push({handle:'term_fixture',worktreePath:owner})
    break
  // TEST_FIELD names what stands in the tab of an OpenCode worker, or what Orca says otherwise.
  case 'terminal show':
    result = {terminal:{handle,worktreePath:ws,connected:true,writable:true,orphaned:false,incarnationId:process.env.TEST_FIELD === 'a new tab at each look' ? ''+Date.now() : 'one',...said('tab ')}}
    break
  case 'terminal read': {
    const field = process.env.TEST_FIELD
    // A second process comes right after the first look and is gone after one more, so the time starts with
    // the next read. That one is slow, so an Enter that still counts from the first look comes too early.
    const early = field === 'short second process' && !fs.existsSync(base+'/short')
    if (early) for (const file of [process.env.HOME+'/second',base+'/short']) fs.writeFileSync(file,'\n')
    else {
      if (field === 'short second process' && !fs.existsSync(base+'/reads')) execFileSync('sleep',['2'])
      fs.appendFileSync(base+'/reads',Date.now()+'\n')
    }
    const first = early ? Date.now() : +fs.readFileSync(base+'/reads','utf8').split('\n')[0]
    const lines = fs.readFileSync(base+'/'+name+'.md','utf8').trimEnd().split('\n')
    if (field === 'another text' || field === 'a text that changes' && Date.now() > first+3000) lines.push('Wait.')
    const tail = ['  New session   +','  ┃',...lines.map(line=>('  ┃  '+line).trimEnd()),'  ┃','  ┃  Build · model','  ╹'+'▀'.repeat(90),'  ~/shop  ctrl+p commands']
    if (field === 'question') tail.splice(1,0,'  Which colour do you want?')
    result = {terminal:{handle,status:'running',source:'screen',limited:false,tail,...said('screen ')}}
    break
  }
  case 'terminal send':
    fs.appendFileSync(base+'/entered',process.argv.slice(4).join(' ')+' '+Date.now()+'\n')
    break
  case 'terminal close':
    result = {close:{handle:tab().handle,ptyKilled:!process.env.TEST_ORCA_KEPT}}
    if (!process.env.TEST_ORCA_KEPT) fs.unlinkSync(live)
    break
  case 'terminal create': {
    const misses = Number(process.env.TEST_ORCA_SELECTOR_MISSES || 0)
    if (misses > 0) {
      const counter = base + '/selector-misses'
      const seen = fs.existsSync(counter) ? Number(fs.readFileSync(counter, 'utf8').trim() || 0) : 0
      if (seen < misses) {
        fs.writeFileSync(counter, String(seen + 1))
        console.log(JSON.stringify({ok: false, error: {code: 'selector_not_found', message: 'selector_not_found'}}))
        process.exit(1)
      }
    }
    const fail = process.env.TEST_ORCA_CREATE_FAIL || ''
    if (fail === 'timeout') {
      process.exit(124)
    }
    if (fail === 'timeout_with_terminal') {
      fs.writeFileSync(live, '')
      process.exit(124)
    }
    if (fail === 'unreadable_reply') {
      process.stdout.write('not-json')
      process.exit(0)
    }
    if (fail) {
      console.log(JSON.stringify({ok: false, error: {code: fail, message: fail}}))
      process.exit(1)
    }
    result = {terminal:{handle}}
    if (process.env.TEST_TOOL === 'codex') {
      const file = ws+'/.codex/hooks.json'
      const {hooks} = JSON.parse(fs.readFileSync(file,'utf8'))
      const config = fs.readFileSync(codex+'/config.toml','utf8')
      for (const [event, native] of [['PreToolUse','pre_tool_use'],['PermissionRequest','permission_request']]) {
        const group = hooks[event][0]
        group.event_name = native
        group.hooks[0].async = false
        const data = JSON.stringify(group,['async','command','event_name','hooks','matcher','timeout','type'])
        const hash = require('node:crypto').createHash('sha256').update(data).digest('hex')
        if (!config.includes(`[hooks.state."${file}:${native}:0:0"]\ntrusted_hash = 'sha256:${hash}'`))
          throw Error('missing hook trust at terminal creation')
      }
    }
    fs.writeFileSync(live,process.env.TEST_TAB ? JSON.stringify({handle}) : '')
    // The tool runs but leaves no transcript, so the start is never confirmed.
    if (process.env.TEST_SILENT) break
    if (process.env.TEST_TOOL) execFileSync(base+'/'+name+'.command',[],{
      env:{...process.env,ORCA_TERMINAL_HANDLE:handle}})
    if (process.env.TEST_FIELD) {
      const id = process.env.TEST_FIELD === 'foreign process' ? 'ses_other' : fs.readFileSync(process.env.HOME+'/imported','utf8')
      const window = require('node:child_process').spawn(process.execPath,['-e','setTimeout(()=>{},60000)','opencode','--session',id],{detached:true,stdio:'ignore'})
      fs.writeFileSync(base+'/window',''+window.pid)
      window.unref()
      if (process.env.TEST_FIELD === 'second process') fs.writeFileSync(process.env.HOME+'/second','\n'.repeat(1000))
    }
    if (process.env.TEST_TOOL === 'claude') {
      const command = fs.readFileSync(base+'/'+name+'.command','utf8')
      const [dir, sessionId] = [/CLAUDE_CONFIG_DIR=(\S+)/,/--session-id ([a-f0-9-]+)/].map(v=>command.match(v)[1])
      const rows = [
        {type:'user',sessionId,cwd:ws,message:{content:fs.readFileSync(base+'/'+name+'.md','utf8').trimEnd()}},
        {type:'assistant',sessionId,cwd:ws,message:{model:process.env.TEST_MODEL || 'fixture-model'}},
      ]
      fs.writeFileSync(dir+'/projects/'+sessionId+'.jsonl',rows.map(v=>JSON.stringify(v)+'\n').join(''))
      break
    }
    const items = [
      {type:'session_meta',payload:{cwd:ws,id:session}},
      {type:'turn_context',payload:{model:process.env.TEST_MODEL || 'fixture-model'}},
      {type:'response_item',payload:{role:'user',content:fs.readFileSync(base+'/'+name+'.md','utf8').trimEnd()}},
    ]
    fs.mkdirSync(codex+'/sessions',{recursive:true})
    fs.writeFileSync(codex+'/sessions/rollout-'+session+'.jsonl',items.map(v=>JSON.stringify(v)+'\n').join(''))
    break
  }
  case 'worktree ps': {
    // `a,b` answers `a` once and then `b`.
    const turns = (process.env.TEST_TURN || 'done').split(',')
    const asked = base+'/asked'
    const turn = fs.existsSync(asked) ? turns.at(-1) : turns[0]
    if (turns.length > 1) fs.writeFileSync(asked,'')
    const agents = open() ? [{orcaSessionId:session,hasLivePty:true,agentType:process.env.TEST_TOOL || 'codex',
      state:turn,agentWait:null,updatedAt:1}] : []
    result = {truncated:false,worktrees:[{path:ws,agents}]}
    break
  }
  case 'orchestration run-list': {
    // Each page has two rows, so a reader that stops at the first one misses the rest.
    const at = process.argv.indexOf('--cursor'), from = at < 0 ? 0 : Number(process.argv[at+1])
    const runs = JSON.parse(process.env.TEST_RUN_LIST || '[]')
    result = {runs:runs.slice(from,from+2), nextCursor:process.env.TEST_RUN_LOOP ? String(from ? 0 : 2) : from+2 < runs.length ? String(from+2) : null}
    break
  }
  default:
    if (key.startsWith('orchestration run-')) {
      const asked = process.argv[process.argv.indexOf('--id')+1]
      const caller = !key.endsWith('show') ? process.argv[process.argv.indexOf('--from')+1]
        : asked === 'run_abcdef12' ? 'term_fixture' : asked.replace('run_','term_')
      const objective = owner && caller === 'term_fixture' ? path.basename(owner) : name
      const id = process.env.TEST_GROUP && caller === 'term_fixture' ? 'run_abcdef12' : caller.replace('term_','run_')
      const pending = key.endsWith('current') && !fs.existsSync(base+'/'+objective+'.run')
      result = {run:pending ? null : {id,objective,coordinator_handle:caller,legacy:0}}
    }
}
console.log(JSON.stringify({ok:true,result}))
