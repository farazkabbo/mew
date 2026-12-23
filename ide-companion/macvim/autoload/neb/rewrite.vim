function! s:Require(value) abort
  if !a:value | throw 'Neb source protocol refused' | endif
endfunction

function! neb#rewrite#Selection(source) abort
  let units = a:source.end - a:source.start
  call s:Require(a:source.visual && units >= 1 && units <= 2000)
  let excerpt = strpart(a:source.source,a:source.byteStart,a:source.byteEnd-a:source.byteStart)
  call s:Require(neb#source#Units(excerpt) == units)
  return excerpt
endfunction

function! neb#rewrite#Begin(state, hello) abort
  call neb#rewrite#Selection(a:state.source)
  let a:hello.type = 'rewrite'
  let a:state.stage = 'selectionRequest'
  call call(a:state.arm,[5000])
  call call(a:state.send,[a:hello])
endfunction

function! neb#rewrite#Message(state, message) abort
  let m = a:message
  let stage = a:state.stage
  let shapes = {'selectionRequest':['type','version','request'],
        \ 'arm':['type','version','request','selection'],
        \ 'resume':['type','version','request','challenge'],
        \ 'verify':['type','version','request','challenge']}
  call s:Require(has_key(shapes,stage))
  call neb#wire#Exact(m,shapes[stage])
  call s:Require(type(m.type) == v:t_string && m.type ==# stage && type(m.version) == v:t_number && m.version == 1)
  call neb#wire#UUID(m.request)
  call s:Require(call(a:state.current,[]))
  let excerpt = neb#rewrite#Selection(a:state.source)
  if stage ==# 'selectionRequest'
    let a:state.previewRequest = m.request
    let a:state.stage = 'arm'
    call call(a:state.arm,[5000])
    call call(a:state.send,[{'type':'selection','version':1,'request':m.request,'selection':excerpt}])
  elseif stage ==# 'arm'
    call s:Require(m.request ==# a:state.previewRequest && type(m.selection) == v:t_string && m.selection ==# excerpt)
    let a:state.stage = 'resume'
    let a:state.focusPhase = 'original'
    call call(a:state.arm,[30000])
    call call(a:state.send,[{'type':'armed','version':1,'request':m.request}])
  elseif stage ==# 'resume'
    call neb#wire#UUID(m.challenge)
    call s:Require(m.request ==# a:state.previewRequest && m.challenge !=# m.request && a:state.focusPhase ==# 'returned')
    let a:state.challenge = m.challenge
    let a:state.stage = 'verify'
    call call(a:state.arm,[95000])
    call call(a:state.send,[{'type':'current','version':1,'request':m.challenge}])
  else
    call neb#wire#UUID(m.challenge)
    call s:Require(m.request ==# a:state.previewRequest && m.challenge !=# m.request && m.challenge !=# a:state.challenge
          \ && m.challenge !=# get(a:state,'sendChallenge',''))
    if has_key(a:state,'sendChallenge')
      let a:state.bodyChallenge = m.challenge
      let a:state.stage = 'offer'
    else
      let a:state.sendChallenge = m.challenge
    endif
    call call(a:state.send,[{'type':'current','version':1,'request':m.challenge}])
  endif
endfunction

" Allow just one observed blur and return while the native observer owns the exact target.
function! neb#rewrite#Focus(state, focused) abort
  if get(a:state,'kind','') !=# 'rewrite' || get(a:state,'stage','') !=# 'resume'
    return 0
  endif
  if !a:focused && a:state.focusPhase ==# 'original'
    let a:state.focusPhase = 'away'
    return 1
  endif
  if a:focused && a:state.focusPhase ==# 'away'
    let a:state.focusPhase = 'returned'
    return 1
  endif
  return 0
endfunction
