function! neb#wire#Exact(value, fields) abort
  if type(a:value) != v:t_dict || sort(keys(a:value)) !=# sort(copy(a:fields))
    throw 'Neb source protocol refused'
  endif
endfunction

function! neb#wire#UUID(value) abort
  if type(a:value) != v:t_string || a:value !~# '^[0-9a-f]\{8}-[0-9a-f]\{4}-[0-9a-f]\{4}-[0-9a-f]\{4}-[0-9a-f]\{12}$'
    throw 'Neb source protocol refused'
  endif
endfunction

function! neb#wire#Host(value) abort
  call neb#wire#Exact(a:value,['type','version','idePid'])
  if type(a:value.type) != v:t_string || a:value.type !=# 'host'
        \ || type(a:value.version) != v:t_number || a:value.version != 1
        \ || type(a:value.idePid) != v:t_number || a:value.idePid <= 0 || a:value.idePid > 2147483647
    throw 'Neb source protocol refused'
  endif
  return a:value.idePid
endfunction

function! neb#wire#NewID() abort
  let bytes = readblob('/dev/urandom', 0, 16)
  if len(bytes) != 16 | throw 'Neb random identifier unavailable' | endif
  let hex = join(map(blob2list(bytes), 'printf("%02x", v:val)'), '')
  return hex[0:7] . '-' . hex[8:11] . '-' . hex[12:15] . '-' . hex[16:19] . '-' . hex[20:31]
endfunction

function! neb#wire#Frame(value) abort
  let bytes = str2blob([json_encode(a:value)])
  let size = len(bytes)
  if size < 1 || size > 131072 | throw 'Neb source protocol refused' | endif
  return list2blob([and(size,255),and(size / 256,255),and(size / 65536,255),and(size / 16777216,255)]) + bytes
endfunction

function! neb#wire#Feed(state, chunk) abort
  if type(a:chunk) != v:t_blob || len(a:state.pending) + len(a:chunk) > 131076
    throw 'Neb source protocol refused'
  endif
  let a:state.pending += a:chunk
  let values = []
  while len(a:state.pending) >= 4
    let n = a:state.pending[0] + a:state.pending[1] * 256 + a:state.pending[2] * 65536 + a:state.pending[3] * 16777216
    if n < 1 || n > 131072 | throw 'Neb source protocol refused' | endif
    if len(a:state.pending) < n + 4 | break | endif
    call remove(a:state.pending,0,3)
    let bytes = remove(a:state.pending,0,n-1)
    " JSON is a single UTF-8 string. Refuse NUL, including its JSON escape form.
    if index(blob2list(bytes),0) >= 0 | throw 'Neb source protocol refused' | endif
    let lines = blob2str(bytes)
    if len(lines) != 1 || lines[0] =~? '\\u0000' | throw 'Neb source protocol refused' | endif
    let value = json_decode(lines[0])
    if type(value) != v:t_dict | throw 'Neb source protocol refused' | endif
    call add(values,value)
  endwhile
  return values
endfunction
