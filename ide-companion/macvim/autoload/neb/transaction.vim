function! s:Require(value) abort
  if !a:value | throw 'Neb source protocol refused' | endif
endfunction
function! s:Echo(state, value) abort
  for [key,value] in items(a:state.echo)
    call s:Require(has_key(a:value,key) && type(a:value[key]) == type(value) && a:value[key] ==# value)
  endfor
endfunction
function! neb#transaction#Message(state, value) abort
  let m = a:value
  call s:Require(call(a:state.current, []))
  if a:state.stage ==# 'host'
    let pid = neb#wire#Host(m)
    let a:state.echo = {'version':1,'session':neb#wire#NewID(),'document':neb#wire#NewID(),
          \ 'revision':a:state.source.revision,'start':a:state.source.start,
          \ 'end':a:state.source.end,'length':a:state.source.length}
    let hello = extend(copy(a:state.echo),{'type':'hello','ide':'macvim','idePid':pid})
    if get(a:state,'kind','apply') ==# 'rewrite'
      call neb#rewrite#Begin(a:state,hello)
    else
      if has_key(a:state,'automatic')
        call neb#wire#UUID(a:state.automatic.prepared)
        let captured = a:state.automatic.capturedAtUnixMs
        call s:Require(type(captured) == v:t_number && captured > 0)
        call extend(hello,{'automatic':v:true,'prepared':a:state.automatic.prepared,'capturedAtUnixMs':captured})
      endif
      let a:state.stage = 'offer'
      call call(a:state.send, [hello])
    endif
  elseif index(['selectionRequest','arm','resume','verify'],a:state.stage) >= 0
    call neb#rewrite#Message(a:state,m)
  elseif a:state.stage ==# 'offer'
    call neb#wire#Exact(m,['type','version','request','session','document','revision','start','end','length','text','expiresAtUnixMs'])
    call s:Require(m.type ==# 'offer')
    call s:Echo(a:state,m)
    call neb#wire#UUID(m.request)
    call s:Require(m.request !=# get(a:state,'previewRequest','') && m.request !=# get(a:state,'challenge','')
          \ && m.request !=# get(a:state,'sendChallenge','') && m.request !=# get(a:state,'bodyChallenge',''))
    call neb#source#Text(m.text)
    call s:Require(type(m.expiresAtUnixMs) == v:t_number && m.expiresAtUnixMs > localtime()*1000+1000 && m.expiresAtUnixMs <= localtime()*1000+120000)
    let a:state.text = m.text
    let a:state.request = m.request
    let a:state.expiry = m.expiresAtUnixMs
    let a:state.stage = 'commit'
    if get(a:state,'kind','apply') ==# 'rewrite'
      call call(a:state.arm,[5000])
    endif
    call call(a:state.send, [extend(copy(a:state.echo),{'type':'ready','request':m.request})])
  elseif a:state.stage ==# 'commit'
    call neb#wire#Exact(m,['type','version','request','session','document','revision','start','end','length','expiresAtUnixMs'])
    call s:Echo(a:state,m)
    call s:Require(m.type ==# 'commit' && m.request ==# a:state.request && m.expiresAtUnixMs == a:state.expiry
          \ && type(m.expiresAtUnixMs) == v:t_number && localtime()*1000+1000 < a:state.expiry && call(a:state.current, []))
    " Consume before mutation, even if a subsequent native operation or Result write fails.
    let a:state.stage = 'finish'
    let status = call(a:state.replace, [a:state.text])
    let a:state.text = ''
    call call(a:state.send, [{'type':'result','version':1,'request':a:state.request,
          \ 'session':a:state.echo.session,'document':a:state.echo.document,'status':status}])
    return status
  else
    throw 'Neb source protocol refused'
  endif
endfunction
