function! s:Require(value) abort
  if !a:value | throw 'Neb source protocol refused' | endif
endfunction

function! neb#automatic#Message(state, message) abort
  let m = a:message
  if a:state.stage ==# 'host'
    let pid = neb#wire#Host(m)
    call s:Require(call(a:state.current,[]))
    if !empty(a:state.after) | call neb#wire#UUID(a:state.after) | endif
    let a:state.stage = 'availability'
    call call(a:state.send,[{'type':'watch','version':1,'idePid':pid,'after':a:state.after}])
    return ''
  endif
  call s:Require(a:state.stage ==# 'availability')
  call neb#wire#Exact(m,['type','version','available','edit'])
  call s:Require(type(m.type) == v:t_string && m.type ==# 'availability'
        \ && type(m.version) == v:t_number && m.version == 1
        \ && type(m.available) == v:t_number && (m.available == 0 || m.available == 1))
  let a:state.stage = 'done'
  if m.available == 0
    call s:Require(type(m.edit) == v:t_string && empty(m.edit))
    return ''
  endif
  call neb#wire#UUID(m.edit)
  call s:Require(!has_key(a:state.retired,m.edit))
  let a:state.retired[m.edit] = 1
  let a:state.after = m.edit
  return call(a:state.current,[]) ? m.edit : ''
endfunction
