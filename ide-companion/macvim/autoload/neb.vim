" Explicit local source companion. No model-supplied command ever reaches Vim execution APIs.
let s:pin = {}
let s:active = {}
let s:epoch = 0
let s:release_team = ''

function! s:Require(value) abort
  if !a:value | throw 'Neb source edit refused' | endif
endfunction

function! s:SignatureOutput(state, channel, message) abort
  if strlen(a:state.output) + strlen(a:message) > 16384
    let a:state.failed = 1
  else
    let a:state.output .= a:message
  endif
endfunction
function! s:SignatureExit(state, job, status) abort
  let a:state.exit = a:status
endfunction
function! s:SignatureClose(state, channel) abort
  let a:state.closed = 1
endfunction
function! s:Command(arguments) abort
  let state = {'output':'', 'exit':-1, 'closed':0, 'failed':0}
  let job = job_start(['/usr/bin/codesign'] + a:arguments,
        \ {'in_io':'null', 'out_mode':'raw', 'err_io':'out', 'cwd':'/', 'stoponexit':'kill',
        \ 'out_cb':function('s:SignatureOutput',[state]),
        \ 'exit_cb':function('s:SignatureExit',[state]), 'close_cb':function('s:SignatureClose',[state])})
  let started = reltime()
  while (!state.closed || state.exit == -1) && !state.failed && reltimefloat(reltime(started)) < 3
    sleep 10m
  endwhile
  if !state.closed || state.failed || state.exit != 0
    call job_stop(job,'kill')
    throw 'Neb signature verification refused'
  endif
  return state.output
endfunction
function! s:Field(output, name) abort
  let rows = filter(split(a:output,"\n"), 'stridx(v:val, a:name . "=") == 0')
  call s:Require(len(rows) == 1)
  return trim(strpart(rows[0],strlen(a:name)+1))
endfunction
function! s:Inspect(path, identifier) abort
  call s:Command(['--verify','--strict',a:path])
  let info = s:Command(['--display','--verbose=4',a:path])
  call s:Require(s:Field(info,'Identifier') ==# a:identifier)
  let hash = s:Field(info,'CDHash')
  call s:Require(hash =~# '^[0-9a-f]\{40,64}$')
  if !empty(s:release_team)
    call s:Require(s:Field(info,'TeamIdentifier') ==# s:release_team)
  endif
  return hash
endfunction
function! s:Resolve(path) abort
  call s:Require(type(a:path) == v:t_string && a:path =~# '^/.*\/Neb\.app$' && a:path !~# '[\r\n]')
  let app = resolve(a:path)
  let helper = app . '/Contents/MacOS/neb-browser-host'
  call s:Require(resolve(helper) ==# helper && executable(helper))
  return {'app':app, 'helper':helper, 'appHash':s:Inspect(app,'app.mew.desktop'),
        \ 'helperHash':s:Inspect(helper,'app.mew.desktop.browser-host')}
endfunction

function! neb#Trust() abort
  call neb#Cancel()
  try
    call s:Require(has('gui_macvim') && has('gui_running'))
    let path = input('Trusted Neb.app: ', '/Applications/Neb.app', 'file')
    let pin = s:Resolve(path)
    let message = empty(s:release_team) ? 'Development build: trust only Neb you built or verified.' : 'Trust this signed Neb build?'
    if confirm(message . "\n" . pin.app . "\nApp CDHash: " . pin.appHash . "\nHelper CDHash: " . pin.helperHash,
          \ "&Cancel\n&Trust This Build",1) != 2 | return | endif
    let s:pin = pin
  catch
    echohl WarningMsg | echomsg 'Neb companion trust was not changed.' | echohl None
  endtry
endfunction
function! neb#ResetTrust() abort
  call neb#Cancel()
  let s:pin = {}
endfunction
function! neb#Cancel() abort
  let s:epoch += 1
  let old = s:active
  let s:active = {}
  if !empty(old)
    if has_key(old,'timer') | call timer_stop(old.timer) | endif
    if has_key(old,'job') | call job_stop(old.job,'kill') | endif
    let old.source.source = ''
    let old.source.lines = []
    let old.text = ''
    let old.pending = 0z
  endif
endfunction
function! neb#Invalidate() abort
  if !empty(s:active) && s:active.stage !=# 'finish' | call neb#Cancel() | endif
endfunction
function! s:Authority(state) abort
  return !empty(s:active) && s:active is a:state && a:state.epoch == s:epoch
        \ && has('gui_macvim') && has('gui_running')
        \ && reltimefloat(reltime(a:state.started)) < 5
endfunction
function! s:Current(state) abort
  return s:Authority(a:state) && neb#source#Current(a:state.source) && s:Authority(a:state)
endfunction
function! s:Replace(state, text) abort
  return neb#source#Replace(a:state.source,a:text,function('s:Authority',[a:state]))
endfunction
function! s:Send(state, value) abort
  call ch_sendraw(a:state.channel,neb#wire#Frame(a:value))
endfunction
function! s:Data(state, channel, chunk) abort
  if empty(s:active) || s:active isnot a:state | return | endif
  try
    let a:state.channel = a:channel
    let messages = neb#wire#Feed(a:state,a:chunk)
    for message in messages
      let status = neb#transaction#Message(a:state,message)
      if a:state.stage ==# 'finish'
        call ch_close_in(a:state.channel)
        if status !=# 'applied'
          echohl WarningMsg | echomsg 'Neb edit result is uncertain. Inspect the source; no retry.' | echohl None
        endif
      endif
    endfor
  catch
    let uncertain = a:state.stage ==# 'finish'
    call neb#Cancel()
    echohl WarningMsg
    echomsg uncertain ? 'Neb edit result is uncertain. Inspect the source; no retry.' : 'Neb refused the prepared source edit.'
    echohl None
  endtry
endfunction
function! s:Exit(state, job, status) abort
  if !empty(s:active) && s:active is a:state
    let complete = a:state.stage ==# 'finish' && a:status == 0
    call neb#Cancel()
    if !complete
      echohl WarningMsg | echomsg 'Neb source connection ended. Inspect the source before preparing another edit.' | echohl None
    endif
  endif
endfunction
function! s:Timeout(state, timer) abort
  if !empty(s:active) && s:active is a:state
    let uncertain = a:state.stage ==# 'finish'
    call neb#Cancel()
    echohl WarningMsg
    echomsg uncertain ? 'Neb edit result is uncertain. Inspect the source; no retry.' : 'Neb source edit expired.'
    echohl None
  endif
endfunction
function! neb#Apply(visual) abort
  call neb#Cancel()
  try
    call s:Require(has('gui_macvim') && has('gui_running') && exists('*blob2str') && !empty(s:pin))
    call s:Require(s:Resolve(s:pin.app) ==# s:pin)
    let state = {'source':neb#source#Capture(a:visual),'epoch':s:epoch,'started':reltime(),
          \ 'stage':'host','text':'','pending':0z}
    let state.current = function('s:Current',[state])
    let state.send = function('s:Send',[state])
    let state.replace = function('s:Replace',[state])
    let s:active = state
    let state.timer = timer_start(5000,function('s:Timeout',[state]))
    let state.job = job_start([s:pin.helper,'--macvim-editor'],{'in_io':'pipe','out_mode':'blob','err_io':'null','cwd':'/',
          \ 'stoponexit':'kill','out_cb':function('s:Data',[state]),'exit_cb':function('s:Exit',[state])})
    call s:Require(job_status(state.job) !=# 'fail')
  catch
    call neb#Cancel()
    echohl WarningMsg | echomsg 'Neb could not apply: use one writable local MacVim source editor and trust the Neb build.' | echohl None
  endtry
endfunction
