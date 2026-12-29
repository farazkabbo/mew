if exists('g:loaded_neb_source') | finish | endif
let g:loaded_neb_source = 1
command! NebTrust call neb#Trust()
command! NebResetTrust call neb#ResetTrust()
command! NebApply call neb#Apply(0)
command! NebCancel call neb#Cancel()
command! NebAutomaticOn call neb#AutomaticOn()
command! NebAutomaticOff call neb#AutomaticOff()
nnoremap <silent> <Plug>(NebApply) <Cmd>call neb#Apply(0)<CR>
xnoremap <silent> <Plug>(NebApply) <Cmd>call neb#Apply(1)<CR>
xnoremap <silent> <Plug>(NebRewrite) <Cmd>call neb#Rewrite()<CR>
augroup NebSourceCompanion
  autocmd!
  autocmd BufLeave BufFilePre WinLeave TabLeave InsertEnter CmdlineEnter ModeChanged VimResized * call neb#Invalidate()
  autocmd OptionSet selection,virtualedit,fileformat,endofline,readonly,modifiable,binary,fileencoding,encoding call neb#Invalidate()
  autocmd FocusLost * call neb#Focus(0)
  autocmd FocusGained * call neb#Focus(1)
  autocmd VimLeavePre * call neb#Cancel()
  autocmd CursorMoved CursorMovedI TextChanged TextChangedI TextChangedP * call neb#Invalidate()
augroup END
