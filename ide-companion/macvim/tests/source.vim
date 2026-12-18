set nocompatible
set encoding=utf-8
set nomodeline
set noswapfile
let &runtimepath = fnamemodify(expand('<sfile>'), ':p:h:h') . ',' . &runtimepath
let s:path = tempname()
call writefile(['a😀b', 'second', 'third'], s:path)
execute 'edit ' . fnameescape(s:path)
call cursor(1,2)
let s:snapshot = neb#source#Capture(0)
call assert_equal(1, s:snapshot.start)
call assert_equal(1, s:snapshot.end)
call assert_equal(17, s:snapshot.length)
call assert_equal(1, neb#source#Current(s:snapshot))
call setline(1, 'changed')
call setline(1, 'a😀b')
call assert_equal(0, neb#source#Current(s:snapshot), 'changedtick rejects changed then restored source')
let s:snapshot = neb#source#Capture(0)
call cursor(2,1)
call assert_equal(0, neb#source#Current(s:snapshot), 'changed caret')
call cursor(1,2)
let s:snapshot = neb#source#Capture(0)
setlocal readonly
call assert_equal(0, neb#source#Current(s:snapshot), 'read only')
setlocal noreadonly
let s:snapshot = neb#source#Capture(0)
call assert_equal('applied', neb#source#Replace(s:snapshot, "literal ${noSnippet}\nmore 😀\n"))
call assert_equal(['aliteral ${noSnippet}', 'more 😀', '😀b', 'second', 'third'], getline(1,'$'))
undo
call assert_equal(['a😀b', 'second', 'third'], getline(1,'$'), 'one Undo restores entire replacement')
call assert_equal(2, neb#source#Units('😀'))
call cursor(1,2)
function! NebTestCharacterSelection() abort
  let visual = neb#source#Capture(1)
  call assert_equal(1,visual.start)
  call assert_equal(3,visual.end)
  call assert_equal('applied',neb#source#Replace(visual,'X'))
endfunction
execute "normal! v\<Cmd>call NebTestCharacterSelection()\<CR>\<Esc>"
call assert_equal(['aXb','second','third'],getline(1,'$'))
undo
call assert_equal(['a😀b','second','third'],getline(1,'$'),'one Undo restores character selection')
set selection=exclusive
call cursor(1,2)
execute "normal! v\<Cmd>call NebTestCharacterSelection()\<CR>\<Esc>"
call assert_equal(['aXb','second','third'],getline(1,'$'),'Vim selects one character when exclusive endpoints coincide')
undo
set selection=inclusive
setlocal fileformat=dos
call cursor(2,1)
let s:snapshot = neb#source#Capture(0)
call assert_equal(5,s:snapshot.start,'CRLF on disk counts as one internal newline')
call assert_equal('applied',neb#source#Replace(s:snapshot,'X'))
call assert_equal(['a😀b','Xsecond','third'],getline(1,'$'))
undo
call assert_equal('dos',&l:fileformat)
call cursor(1,1)
function! NebTestLineSelection() abort
  let visual=neb#source#Capture(1)
  call assert_equal('applied',neb#source#Replace(visual,"one\n"))
endfunction
execute "normal! Vj\<Cmd>call NebTestLineSelection()\<CR>\<Esc>"
call assert_equal(['one','third'],getline(1,'$'))
undo
call assert_equal(['a😀b','second','third'],getline(1,'$'),'one Undo restores line selection and deletion')
call cursor(1,1)
let s:snapshot=neb#source#Capture(0)
call assert_equal('refused',neb#source#Replace(s:snapshot,'never', { -> 0 }))
call assert_equal(['a😀b','second','third'],getline(1,'$'),'cancelled authority before first mutation')
for s:kind in ['terminal','prompt','nofile','quickfix']
  let &l:buftype = s:kind
  try
    call neb#source#Capture(0)
    call assert_report('unsafe buffer accepted: ' . s:kind)
  catch
  endtry
  setlocal buftype=
endfor
call delete(s:path)
call writefile(v:errors, '/tmp/neb-macvim-source-errors.txt')
if !empty(v:errors) | cquit | endif
qa!
