set nocompatible
set encoding=utf-8
set nomodeline
set noswapfile
let &runtimepath = fnamemodify(expand('<sfile>'), ':p:h:h') . ',' . &runtimepath
let s:path = tempname()
call writefile(repeat([repeat('a',1999)],2000),s:path)
execute 'edit ' . fnameescape(s:path)
call cursor(2000,1999)
let s:started = reltime()
let s:snapshot = neb#source#Capture(0)
let s:capture = reltimefloat(reltime(s:started))
call assert_equal(3999999,s:snapshot.length,'near the supported four-million UTF-16 limit')
call assert_equal(3999998,s:snapshot.start,'normal-mode EOF caret')
let s:started = reltime()
for s:i in range(100)
  call assert_true(neb#source#Current(s:snapshot))
endfor
let s:current = reltimefloat(reltime(s:started))
call assert_true(s:capture < 5.0,'one bounded capture must fit the transaction preparation budget')
call assert_true(s:current < 0.75,'waiting checks must not recapture or hash the large source')
call setline(2000,repeat('b',1999))
call assert_false(neb#source#Current(s:snapshot),'programmatic revision invalidates without physical input')
call writefile([printf('3999999 UTF-16 units: capture %.6fs; 100 current checks %.6fs',s:capture,s:current)],'/tmp/neb-macvim-performance.txt')
call delete(s:path)
call writefile(v:errors,'/tmp/neb-macvim-performance-errors.txt')
if !empty(v:errors) | cquit | endif
qa!
