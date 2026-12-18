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

let s:host = {'type':'host','version':1,'idePid':42}
let s:nonce = '00000000-0000-4000-8000-000000000002'
let s:request = {'type':'selectionRequest','version':1,'request':s:nonce}
let s:preview = {'type':'arm','version':1,'request':s:nonce,'selection':'😀'}
function! s:Arm(state, milliseconds) abort
  call add(a:state.deadlines, a:milliseconds)
endfunction
function! s:Rewrite() abort
  let state = s:Fixture()
  let state.kind = 'rewrite'
  let state.source.source = 'é😀 x'
  let state.source.byteStart = 2
  let state.source.byteEnd = 6
  let state.source.visual = 1
  let state.source.length = 5
  let state.deadlines = []
  let state.arm = function('s:Arm',[state])
  return state
endfunction

let s:rewrite = s:Rewrite()
call neb#transaction#Message(s:rewrite,s:host)
call assert_equal('rewrite',s:rewrite.sent[0].type)
call assert_false(has_key(s:rewrite.sent[0],'selection'))
call assert_false(has_key(s:rewrite.sent[0],'source'))
call neb#transaction#Message(s:rewrite,s:request)
call assert_equal({'type':'selection','version':1,'request':s:nonce,'selection':'😀'},s:rewrite.sent[1])
call neb#transaction#Message(s:rewrite,s:preview)
let s:challenge = '00000000-0000-4000-8000-000000000003'
let s:resume = {'type':'resume','version':1,'request':s:nonce,'challenge':s:challenge}
call assert_equal({'type':'armed','version':1,'request':s:nonce},s:rewrite.sent[2])
call assert_true(neb#rewrite#Focus(s:rewrite,0))
call assert_true(neb#rewrite#Focus(s:rewrite,1))
call neb#transaction#Message(s:rewrite,s:resume)
call assert_equal({'type':'current','version':1,'request':s:challenge},s:rewrite.sent[3])
call assert_equal(0,s:rewrite.edits)
let s:sendChallenge = '00000000-0000-4000-8000-000000000004'
let s:verify = {'type':'verify','version':1,'request':s:nonce,'challenge':s:sendChallenge}
call neb#transaction#Message(s:rewrite,s:verify)
call assert_equal({'type':'current','version':1,'request':s:sendChallenge},s:rewrite.sent[4])
try
  call neb#transaction#Message(s:rewrite,s:verify)
  call assert_report('duplicate upload verification accepted')
catch /^Neb source protocol refused/
endtry
let s:bodyVerify = {'type':'verify','version':1,'request':s:nonce,'challenge':'00000000-0000-4000-8000-000000000005'}
call neb#transaction#Message(s:rewrite,s:bodyVerify)
call assert_equal({'type':'current','version':1,'request':s:bodyVerify.challenge},s:rewrite.sent[5])
call neb#transaction#Message(s:rewrite,s:Offer(s:rewrite))
call assert_equal('applied',neb#transaction#Message(s:rewrite,s:Commit(s:rewrite)))
call assert_equal(1,s:rewrite.edits)

" A changedtick/selection invalidation with no physical input cannot ACK the HTTP send.
let s:stale = s:Rewrite()
call neb#transaction#Message(s:stale,s:host)
call neb#transaction#Message(s:stale,s:request)
call neb#transaction#Message(s:stale,s:preview)
call neb#rewrite#Focus(s:stale,0)
call neb#rewrite#Focus(s:stale,1)
call neb#transaction#Message(s:stale,s:resume)
let s:stale.live = 0
try
  call neb#transaction#Message(s:stale,s:verify)
  call assert_report('changed producer accepted upload verification')
catch /^Neb source protocol refused/
endtry
call assert_equal(4,len(s:stale.sent))

for s:fault in ['changedPreview','foreignNonce','extraPreviewField','offerBeforeApprove','changeBeforeApprove','reusePreviewNonce']
  let s:rewrite = s:Rewrite()
  call neb#transaction#Message(s:rewrite,s:host)
  call neb#transaction#Message(s:rewrite,s:request)
  let s:incoming = copy(s:preview)
  if s:fault ==# 'changedPreview' | let s:incoming.selection = 'outside the source' | endif
  if s:fault ==# 'foreignNonce' | let s:incoming.request = s:Offer(s:rewrite).request | endif
  if s:fault ==# 'extraPreviewField' | let s:incoming.path = '/tmp/source' | endif
  try
    call neb#transaction#Message(s:rewrite,s:incoming)
    if s:fault ==# 'offerBeforeApprove'
      call neb#transaction#Message(s:rewrite,s:Offer(s:rewrite))
    elseif s:fault ==# 'changeBeforeApprove'
      let s:rewrite.live = 0
      call neb#transaction#Message(s:rewrite,s:resume)
    elseif s:fault ==# 'reusePreviewNonce'
      call neb#rewrite#Focus(s:rewrite,0)
      call neb#rewrite#Focus(s:rewrite,1)
      call neb#transaction#Message(s:rewrite,s:resume)
      let s:offer = s:Offer(s:rewrite)
      let s:offer.request = s:nonce
      call neb#transaction#Message(s:rewrite,s:offer)
    endif
    call assert_report('unsafe rewrite accepted: '.s:fault)
  catch /^Neb source protocol refused/
  endtry
  call assert_equal(0,s:rewrite.edits,s:fault)
endfor

let s:watch = s:Fixture()
let s:watch.retired = {}
let s:watch.after = ''
call neb#automatic#Message(s:watch,s:host)
call assert_equal({'type':'watch','version':1,'idePid':42,'after':''},s:watch.sent[0])
let s:notice = {'type':'availability','version':1,'available':1,'edit':s:nonce}
let s:watch.live = 0
call assert_equal('',neb#automatic#Message(s:watch,s:notice))
call assert_true(has_key(s:watch.retired,s:nonce),'retire an ID even after the source changed')
let s:watch.live = 1
let s:watch.stage = 'availability'
try
  call neb#automatic#Message(s:watch,s:notice)
  call assert_report('a pending ID was accepted twice')
catch /^Neb source protocol refused/
endtry

let s:auto = s:Fixture()
let s:auto.automatic = {'prepared':s:nonce,'capturedAtUnixMs':1234567890000}
call neb#transaction#Message(s:auto,s:host)
call assert_equal(v:true,s:auto.sent[0].automatic)
call assert_equal(s:nonce,s:auto.sent[0].prepared)
call assert_equal(1234567890000,s:auto.sent[0].capturedAtUnixMs)
call assert_false(has_key(s:auto.sent[0],'source'))
call assert_false(has_key(s:auto.sent[0],'selection'))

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
