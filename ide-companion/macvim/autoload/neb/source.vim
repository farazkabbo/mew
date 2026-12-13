" Source-buffer functions only. Never execute replacement text, keys or remote expressions.
function! s:Require(value) abort
  if !a:value | throw 'Neb source edit refused' | endif
endfunction

function! neb#source#Units(text) abort
  let units = 0
  for point in str2list(a:text, 1)
    let units += point > 65535 ? 2 : 1
  endfor
  return units
endfunction

function! s:Shape() abort
  let name = bufname('%')
  return &encoding ==# 'utf-8' && (&l:fileencoding ==# '' || &l:fileencoding ==# 'utf-8')
        \ && &l:buftype ==# '' && &l:modifiable && !&l:readonly && !&l:binary
        \ && &undolevels >= 0 && buflisted(bufnr('%')) && !empty(name)
        \ && name !~# '^\a\w*://' && getftype(fnamemodify(name, ':p')) ==# 'file'
        \ && filewritable(fnamemodify(name, ':p')) == 1 && !pumvisible()
        \ && empty(reg_executing()) && empty(reg_recording())
endfunction

function! s:Offset(position, source) abort
  let line = a:position[1]
  let column = a:position[2]
  call s:Require(line >= 1 && line <= line('$') && column >= 1 && a:position[3] == 0)
  let prefix = line == 1 ? 0 : line2byte(line) - 1
  let offset = prefix + min([column - 1, strlen(getline(line))])
  call s:Require(offset <= strlen(a:source))
  return offset
endfunction

function! neb#source#Capture(visual) abort
  call s:Require(s:Shape())
  let lines = getline(1, '$')
  " Embedded NUL is represented as NL in a Vim line; refuse it before joining lines.
  call s:Require(empty(filter(copy(lines), 'stridx(v:val, "\n") >= 0')))
  let source = join(lines, "\n")
  call s:Require(strlen(source) <= 16000000 && neb#source#Units(source) <= 4000000)
  call s:Require(join(blob2str(str2blob([source])), "\n") ==# source)
  let cursor = getcurpos()
  let mode = mode(1)
  if a:visual
    call s:Require(mode ==# 'v' || mode ==# 'V')
    let anchor = getpos('v')
    let first = s:Offset(anchor, source)
    let last = s:Offset(cursor, source)
    let start = min([first, last])
    let end = max([first, last])
    if mode ==# 'V'
      let top = min([anchor[1], cursor[1]])
      let bottom = max([anchor[1], cursor[1]])
      let start = top == 1 ? 0 : line2byte(top) - 1
      let end = bottom == line('$') ? strlen(source) : line2byte(bottom + 1) - 1
    elseif &selection !=# 'exclusive'
      let end += strlen(matchstr(strpart(source, end), '^.'))
    endif
  else
    call s:Require(mode ==# 'n' || mode ==# 'ce')
    let anchor = []
    let start = s:Offset(cursor, source)
    let end = start
  endif
  call s:Require(start >= 0 && start <= end && end <= strlen(source))
  let value = {'source': source, 'lines': lines, 'byteStart': start, 'byteEnd': end,
        \ 'start': neb#source#Units(strpart(source, 0, start)),
        \ 'end': neb#source#Units(strpart(source, 0, end)), 'length': neb#source#Units(source),
        \ 'revision': sha256(source), 'tick': b:changedtick, 'buffer': bufnr('%'),
        \ 'window': win_getid(), 'tab': tabpagenr(), 'cursor': cursor, 'anchor': anchor,
        \ 'mode': mode, 'visual': a:visual, 'name': bufname('%'), 'selection': &selection,
        \ 'format': &l:fileformat, 'eol': &l:endofline, 'modified': &l:modified,
        \ 'syntax': &l:syntax, 'filetype': &l:filetype}
  call s:Require(s:Shape())
  return value
endfunction

function! neb#source#Current(snapshot) abort
  try
    return a:snapshot ==# neb#source#Capture(a:snapshot.visual)
  catch
    return 0
  endtry
endfunction

function! neb#source#Text(text) abort
  call s:Require(type(a:text) == v:t_string && strchars(a:text) >= 1 && strchars(a:text) <= 12000)
  for point in str2list(a:text, 1)
    call s:Require(point >= 32 || point == 9 || point == 10 || point == 13)
  endfor
  call s:Require(join(blob2str(str2blob([a:text])), "\n") ==# a:text)
endfunction

function! neb#source#Replace(snapshot, text, ...) abort
  call neb#source#Text(a:text)
  call s:Require(neb#source#Current(a:snapshot))
  " All fixed buffer primitives execute synchronously in this single Vim function.
  " Vim documents a function's changes as one undo block; there is no job wait/yield here.
  let replacement = strpart(a:snapshot.source, 0, a:snapshot.byteStart) . a:text
        \ . strpart(a:snapshot.source, a:snapshot.byteEnd)
  let before = split(strpart(a:snapshot.source,0,a:snapshot.byteStart), "\n", 1)
  let through = split(strpart(a:snapshot.source,0,a:snapshot.byteEnd), "\n", 1)
  let after = split(strpart(a:snapshot.source,a:snapshot.byteEnd), "\n", 1)
  let first = len(before)
  let last = len(through)
  let lines = split(before[-1] . a:text . after[0], "\n", 1)
  let old_count = last - first + 1
  let common = min([old_count,len(lines)])
  let changed = 0
  try
    let &g:undolevels = &g:undolevels
    call s:Require(neb#source#Current(a:snapshot))
    if a:0 | call s:Require(call(a:1, [])) | endif
    let changed = 1
    call s:Require(setbufline(a:snapshot.buffer, first, lines[0:common-1]) == 0)
    if len(lines) > old_count
      call s:Require(appendbufline(a:snapshot.buffer,last,lines[old_count:]) == 0)
    elseif len(lines) < old_count
      call s:Require(deletebufline(a:snapshot.buffer,first+len(lines),last) == 0)
    endif
    call s:Require(join(getline(1, '$'), "\n") ==# replacement)
    return 'applied'
  catch
    " A partial or failed native operation is uncertain. Never retry or auto-undo other work.
    return changed ? 'unknown' : 'refused'
  endtry
endfunction
