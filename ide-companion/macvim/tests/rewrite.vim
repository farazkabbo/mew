set nocompatible
set encoding=utf-8
set nomodeline
set columns=100 lines=32
let &runtimepath = fnamemodify(expand('<sfile>'), ':p:h:h') . ',' . &runtimepath
let s:file = tempname()
call writefile(['A 😀 B','next line'],s:file)
execute 'edit' fnameescape(s:file)
function! s:LeaseCases() abort
  let source = neb#source#Capture(1)
  call assert_equal('😀',neb#rewrite#Selection(source))
  let lease = {'kind':'rewrite','stage':'resume','focusPhase':'original'}
  call assert_false(neb#rewrite#Focus(lease,1))
  call assert_true(neb#rewrite#Focus(lease,0))
  call assert_false(neb#rewrite#Focus(lease,0))
  call assert_true(neb#rewrite#Focus(lease,1))
  call assert_false(neb#rewrite#Focus(lease,0))
  call assert_false(neb#rewrite#Focus({'kind':'apply','stage':'offer'},0))
  call assert_true(neb#source#Current(source))
endfunction

xnoremap <silent> <F7> <Cmd>call <SID>LeaseCases()<CR>
call cursor(1,3)
call feedkeys("v\<F7>\<Esc>",'xt')
call delete(s:file)
if !empty(v:errors)
  for s:error in v:errors
    echomsg s:error
  endfor
  cquit
endif
qa!
