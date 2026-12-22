'use strict';
const fs = require('node:fs');
const path = require('node:path');

const agents = {
  antigravity: { title:'Antigravity CLI', file:'agy.exe', root:'LOCALAPPDATA', dir:'agy/bin', login:['login'] },
  claude: { title:'Claude Code', file:'claude.exe', root:'USERPROFILE', dir:'.local/bin', login:['auth','login'] }
};
function agentFor(kind) {
  switch (kind) {
    case 'antigravity': case 'antigravity-continue': case 'antigravity-login': return 'antigravity';
    case 'claude': case 'claude-continue': case 'claude-login': return 'claude';
    default: return null;
  }
}

// Use only the official executable names. Never interpret a renderer-supplied
// program, command line, or a relative PATH entry in the selected project.
function agentCommand(kind, source=process.env) {
  const agent = agentFor(kind);
  if (!agent) throw new Error('Jenis terminal tidak dikenal.');
  const {title,file,root,dir,login} = agents[agent];
  const paths = (source.Path || source.PATH || '').split(path.delimiter).map(p=>p.replace(/^"(.*)"$/,'$1'));
  if (source[root]) paths.unshift(path.join(source[root],dir));
  const exe = paths.filter(p=>path.isAbsolute(p) && !/^[/\\](?![/\\])/.test(p))
    .map(p=>path.join(p,file)).find(p=>fs.statSync(p,{throwIfNoEntry:false})?.isFile());
  if (!exe) throw new Error(title+' tidak ditemukan. Pasang '+file+' lalu buka ulang Super Terminal.');
  const args=kind.endsWith('-login') ? [...login] : kind.endsWith('-continue') ? ['--continue'] : [];
  return {exe,args};
}

function terminalEnvironment(source, agent) {
  const env = {};
  for (const [key,value] of Object.entries(source)) {
    if (/^(CODEX_|OPENAI_|CHATGPT_|ELECTRON_|WEBVIEW2_|NODE_OPTIONS$|NODE_PATH$|RUST_LOG$|RUST_BACKTRACE$|TERM$|COLORTERM$|CLAUDECODE$)/i.test(key)) continue;
    if (agent!=='claude' && /^(ANTHROPIC_|CLAUDE_)/i.test(key)) continue;
    if (agent!=='antigravity' && /^(AGY_|ANTIGRAVITY_|GEMINI_API_KEY$|GOOGLE_API_KEY$)/i.test(key)) continue;
    env[key] = value;
  }
  return {...env,TERM:'xterm-256color',COLORTERM:'truecolor'};
}

module.exports = {agentFor,agentCommand,terminalEnvironment};
