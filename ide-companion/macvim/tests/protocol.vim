set nocompatible
set encoding=utf-8
set nomodeline
let &runtimepath = fnamemodify(expand('<sfile>'), ':p:h:h') . ',' . &runtimepath
function! s:Current(state) abort
  return a:state.live
endfunction
function! s:Send(state, message) abort
  call add(a:state.sent,a:message)
endfunction
function! s:Replace(state, text) abort
  let a:state.edits += 1
  call assert_equal('literal 😀',a:text)
  return a:state.outcome
endfunction
function! s:Fixture() abort
  let state = {'stage':'host','source':{'revision':repeat('a',64),'start':1,'end':3,'length':4},
        \ 'sent':[],'live':1,'edits':0,'outcome':'applied'}
  let state.current = function('s:Current',[state])
  let state.send = function('s:Send',[state])
  let state.replace = function('s:Replace',[state])
  return state
endfunction
function! s:Offer(state) abort
  return extend(copy(a:state.echo),{'type':'offer','request':'00000000-0000-4000-8000-000000000001',
        \ 'text':'literal 😀','expiresAtUnixMs':localtime()*1000+5000})
endfunction
function! s:Commit(state) abort
  return extend(copy(a:state.echo),{'type':'commit','request':a:state.request,'expiresAtUnixMs':a:state.expiry})
endfunction
let s:state=s:Fixture()
call neb#transaction#Message(s:state,{'type':'host','version':1,'idePid':42})
call assert_equal('macvim',s:state.sent[0].ide)
call assert_equal(42,s:state.sent[0].idePid)
call assert_false(has_key(s:state.sent[0],'source'))
call assert_false(has_key(s:state.sent[0],'path'))
call neb#transaction#Message(s:state,s:Offer(s:state))
call assert_equal('ready',s:state.sent[1].type)
call assert_equal('applied',neb#transaction#Message(s:state,s:Commit(s:state)))
call assert_equal('result',s:state.sent[2].type)
call assert_equal(1,s:state.edits)
try
  call neb#transaction#Message(s:state,s:Commit(s:state))
  call assert_report('duplicate commit accepted')
catch
endtry
call assert_equal(1,s:state.edits,'no duplicate mutation')
for s:fault in ['extra','revision','range','request','expired','control','cancel','version']
  let s:state=s:Fixture()
  call neb#transaction#Message(s:state,{'type':'host','version':1,'idePid':42})
  let s:offer=s:Offer(s:state)
  if s:fault ==# 'extra' | let s:offer.extra=1 | endif
  if s:fault ==# 'revision' | let s:offer.revision=repeat('b',64) | endif
  if s:fault ==# 'range' | let s:offer.start=0 | endif
  if s:fault ==# 'request' | let s:offer.request='invalid' | endif
  if s:fault ==# 'expired' | let s:offer.expiresAtUnixMs=localtime()*1000 | endif
  if s:fault ==# 'control' | let s:offer.text="\e" | endif
  if s:fault ==# 'cancel' | let s:state.live=0 | endif
  if s:fault ==# 'version' | let s:offer.version='1' | endif
  try
    call neb#transaction#Message(s:state,s:offer)
    call assert_report('unsafe offer accepted: '.s:fault)
  catch
  endtry
  call assert_equal(0,s:state.edits,s:fault)
endfor
for s:outcome in ['unknown','refused']
  let s:state=s:Fixture()
  let s:state.outcome=s:outcome
  call neb#transaction#Message(s:state,{'type':'host','version':1,'idePid':42})
  call neb#transaction#Message(s:state,s:Offer(s:state))
  call assert_equal(s:outcome,neb#transaction#Message(s:state,s:Commit(s:state)))
  call assert_equal(s:outcome,s:state.sent[2].status)
endfor
let s:wire={'pending':0z}
let s:frame=neb#wire#Frame({'text':'😀'})
call assert_equal([],neb#wire#Feed(s:wire,s:frame[0:1]))
call assert_equal([{'text':'😀'}],neb#wire#Feed(s:wire,s:frame[2:]))
for s:frame in [0z00000000,0z01000200,0z01000000ff,0z020000007b]
  try
    let s:wire={'pending':0z}
    let s:parsed=neb#wire#Feed(s:wire,s:frame)
    if empty(s:wire.pending) | call assert_report('malformed frame accepted') | endif
  catch
  endtry
endfor
call writefile(v:errors,'/tmp/neb-macvim-protocol-errors.txt')
if !empty(v:errors) | cquit | endif
qa!
