if exists('g:loaded_neb_source') | finish | endif
let g:loaded_neb_source = 1
command! NebTrust call neb#Trust()
command! NebResetTrust call neb#ResetTrust()
command! NebApply call neb#Apply(0)
command! NebCancel call neb#Cancel()
nnoremap <silent> <Plug>(NebApply) <Cmd>call neb#Apply(0)<CR>
xnoremap <silent> <Plug>(NebApply) <Cmd>call neb#Apply(1)<CR>
augroup NebSourceCompanion
  autocmd!
  autocmd BufLeave WinLeave TabLeave FocusLost InsertEnter CmdlineEnter VimLeavePre * call neb#Cancel()
  autocmd CursorMoved CursorMovedI TextChanged TextChangedI TextChangedP * call neb#Invalidate()
augroup END
