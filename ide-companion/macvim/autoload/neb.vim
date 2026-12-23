" Local source companion. Replacement text only reaches the source-buffer primitives.
let s:pin = {}
let s:active = {}
let s:watch = {}
let s:watchTimer = -1
let s:watchStarting = 0
let s:focused = 1
let s:retired = {}
let s:after = ''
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
function! s:Dispose(state) abort
  if empty(a:state) | return | endif
  if has_key(a:state,'timer') | call timer_stop(a:state.timer) | endif
  if has_key(a:state,'job') | call job_stop(a:state.job,'kill') | endif
  let a:state.source = {}
  let a:state.text = ''
  let a:state.pending = 0z
endfunction
function! s:CancelActive() abort
  let old = s:active
  let s:active = {}
  call s:Dispose(old)
endfunction
function! s:CancelWatch() abort
  let old = s:watch
  let s:watch = {}
  call s:Dispose(old)
endfunction
function! neb#Cancel() abort
  call neb#AutomaticOff()
  call s:CancelActive()
endfunction
function! neb#Invalidate() abort
  let s:epoch += 1
  call s:CancelWatch()
  if !empty(s:active) && s:active.stage !=# 'finish' | call s:CancelActive() | endif
endfunction
function! neb#Focus(focused) abort
  let s:focused = a:focused
  if neb#rewrite#Focus(s:active,a:focused)
    call s:CancelWatch()
    return
  endif
  call neb#Invalidate()
endfunction
function! s:Elapsed(state) abort
  return reltimefloat(reltime(a:state.started)) * 1000.0
endfunction
function! s:Authority(state) abort
  return !empty(s:active) && s:active is a:state && a:state.epoch == s:epoch
        \ && s:focused && has('gui_macvim') && has('gui_running')
        \ && s:Elapsed(a:state) < a:state.deadline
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
function! s:Arm(state, milliseconds) abort
  if has_key(a:state,'timer') | call timer_stop(a:state.timer) | endif
  let elapsed = s:Elapsed(a:state)
  let remaining = min([a:milliseconds,float2nr(a:state.total - elapsed)])
  call s:Require(remaining > 0)
  let a:state.deadline = elapsed + remaining
  let a:state.timer = timer_start(remaining,function('s:Timeout',[a:state]))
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
    call s:CancelActive()
    echohl WarningMsg
    echomsg uncertain ? 'Neb edit result is uncertain. Inspect the source; no retry.' : 'Neb refused the prepared source edit.'
    echohl None
  endtry
endfunction
function! s:Exit(state, job, status) abort
  if !empty(s:active) && s:active is a:state
    let complete = a:state.stage ==# 'finish' && a:status == 0
    call s:CancelActive()
    if !complete
      echohl WarningMsg | echomsg 'Neb source connection ended. Inspect the source before preparing another edit.' | echohl None
    endif
  endif
endfunction
function! s:Timeout(state, timer) abort
  if !empty(s:active) && s:active is a:state
    let uncertain = a:state.stage ==# 'finish'
    call s:CancelActive()
    echohl WarningMsg
    echomsg uncertain ? 'Neb edit result is uncertain. Inspect the source; no retry.' : 'Neb source edit expired.'
    echohl None
  endif
endfunction
function! s:Available() abort
  return s:focused && has('gui_macvim') && has('gui_running') && exists('*blob2str') && exists('*utf16idx') && !empty(s:pin)
endfunction
function! s:Launch(snapshot, kind, automatic) abort
  let epoch = s:epoch
  call s:Require(s:Available() && s:Resolve(s:pin.app) ==# s:pin && epoch == s:epoch
        \ && neb#source#Current(a:snapshot) && empty(s:active))
  let rewrite = a:kind ==# 'rewrite'
  let state = {'source':a:snapshot,'epoch':epoch,'started':reltime(),'kind':a:kind,
        \ 'total':rewrite ? 130000 : 5000,'stage':'host','text':'','pending':0z}
  if !empty(a:automatic) | let state.automatic = a:automatic | endif
  let state.current = function('s:Current',[state])
  let state.send = function('s:Send',[state])
  let state.replace = function('s:Replace',[state])
  let state.arm = function('s:Arm',[state])
  let s:active = state
  call s:Arm(state,5000)
  let state.job = job_start([s:pin.helper,rewrite ? '--macvim-rewrite' : '--macvim-editor'],
        \ {'in_io':'pipe','out_mode':'blob','err_io':'null','cwd':'/', 'stoponexit':'kill',
        \ 'out_cb':function('s:Data',[state]),'exit_cb':function('s:Exit',[state])})
  call s:Require(job_status(state.job) !=# 'fail')
endfunction
function! neb#Apply(visual) abort
  call neb#Invalidate()
  call s:CancelActive()
  try
    call s:Launch(neb#source#Capture(a:visual),'apply',{})
  catch
    call s:CancelActive()
    echohl WarningMsg | echomsg 'Neb could not apply: use one writable local MacVim source editor and trust the Neb build.' | echohl None
  endtry
endfunction
function! neb#Rewrite() abort
  call neb#Invalidate()
  call s:CancelActive()
  try
    let source = neb#source#Capture(1)
    call neb#rewrite#Selection(source)
    call s:Launch(source,'rewrite',{})
  catch
    call s:CancelActive()
    echohl WarningMsg | echomsg 'Neb could not start a rewrite. Select text in one writable local MacVim buffer and trust the Neb build.' | echohl None
  endtry
endfunction

function! s:WatchCurrent(state) abort
  try
    return s:watch is a:state && s:watchTimer != -1 && a:state.epoch == s:epoch
          \ && s:Available() && a:state.identity ==# neb#source#Identity(a:state.identity.visual)
  catch
    return 0
  endtry
endfunction
function! s:WatchDone(state, unused) abort
  if s:watch is a:state | call s:CancelWatch() | endif
endfunction
function! s:WatchData(state, channel, chunk) abort
  if s:watch isnot a:state | return | endif
  try
    let a:state.channel = a:channel
    let prepared = ''
    for message in neb#wire#Feed(a:state,a:chunk)
      let prepared = neb#automatic#Message(a:state,message)
      let s:after = a:state.after
    endfor
    if a:state.stage !=# 'done' | return | endif
    call s:Require(empty(a:state.pending))
    let identity = a:state.identity
    let captured = a:state.captured
    call s:CancelWatch()
    if !empty(prepared)
      let s:watchStarting = 1
      try
        let source = neb#source#Capture(identity.visual)
        call s:Require(source.identity ==# identity)
        call s:Launch(source,'apply',{'prepared':prepared,'capturedAtUnixMs':captured})
      catch
        call s:CancelActive()
      finally
        let s:watchStarting = 0
      endtry
    endif
  catch
    call s:CancelWatch()
  endtry
endfunction
function! s:VerifyWatch(state, job, status) abort
  if s:watch isnot a:state | return | endif
  try
    call s:Require(a:status == 0 && s:WatchCurrent(a:state))
    call s:Require(resolve(s:pin.app) ==# s:pin.app && resolve(s:pin.helper) ==# s:pin.helper)
    if !empty(a:state.checks)
      let [path, hash] = remove(a:state.checks,0)
      " codesign checks the current signature and the previously approved CDHash in one job.
      let a:state.job = job_start(['/usr/bin/codesign','--verify','--strict','-R',
            \ 'cdhash H"' . hash . '"',path], {'in_io':'null','out_io':'null','err_io':'null',
            \ 'cwd':'/','stoponexit':'kill','exit_cb':function('s:VerifyWatch',[a:state])})
    else
      let a:state.job = job_start([s:pin.helper,'--macvim-watch'],
            \ {'in_io':'pipe','out_mode':'blob','err_io':'null','cwd':'/', 'stoponexit':'kill',
            \ 'out_cb':function('s:WatchData',[a:state]),'close_cb':function('s:WatchDone',[a:state])})
    endif
    call s:Require(job_status(a:state.job) !=# 'fail')
  catch
    call s:CancelWatch()
  endtry
endfunction
function! s:Watch(timer) abort
  let mode = mode(1)
  if a:timer != s:watchTimer || s:watchStarting || !empty(s:active) || !empty(s:watch)
        \ || !s:Available() || index(['n','v','V'],mode) < 0
    return
  endif
  let s:watchStarting = 1
  try
    let epoch = s:epoch
    let identity = neb#source#Identity(mode !=# 'n')
    " Upper bound the capture time at Vim's one-second clock resolution.
    let captured = localtime() * 1000 + 999
    let state = {'identity':identity,'captured':captured,'epoch':epoch,
          \ 'stage':'host','pending':0z,'after':s:after,'retired':s:retired,
          \ 'checks':[[s:pin.app,s:pin.appHash],[s:pin.helper,s:pin.helperHash]]}
    let state.current = function('s:WatchCurrent',[state])
    let state.send = function('s:Send',[state])
    let s:watch = state
    let state.timer = timer_start(25000,function('s:WatchDone',[state]))
    call s:VerifyWatch(state,0,0)
  catch
    call s:CancelWatch()
  finally
    let s:watchStarting = 0
  endtry
endfunction
function! neb#AutomaticOn() abort
  if s:watchTimer != -1 | return | endif
  if !s:Available()
    echohl WarningMsg | echomsg 'Trust the Neb build in MacVim before enabling automatic source editing.' | echohl None
    return
  endif
  let epoch = s:epoch
  let choice = confirm("Automatically apply Neb's prepared text to the same focused local source in this MacVim session?\nUse :NebAutomaticOff or :NebCancel to stop. Undo reverses each edit.",
        \ "&Cancel\n&Enable Automatic Editing",1)
  if choice != 2 || s:epoch != epoch || !s:Available() | return | endif
  let s:watchTimer = timer_start(3000,function('s:Watch'),{'repeat':-1})
  echomsg 'Neb automatic source editing is on for this MacVim session.'
endfunction
function! neb#AutomaticOff() abort
  let s:epoch += 1
  if s:watchTimer != -1
    call timer_stop(s:watchTimer)
    let s:watchTimer = -1
  endif
  call s:CancelWatch()
  if has_key(s:active,'automatic') | call s:CancelActive() | endif
endfunction
