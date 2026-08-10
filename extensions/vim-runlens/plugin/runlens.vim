if exists('g:runlens_loaded') | finish | endif
let g:runlens_loaded = 1

if !executable('runlens')
  echohl WarningMsg
  echom 'runlens: binary not found in $PATH - install from https://github.com/anomalyco/runlens'
  echohl None
  finish
endif

command! RunLensList   call s:list()
command! RunLensRecord  call s:record()
command! RunLensStatus  call s:status()

function! s:list()
  let out = system('runlens list --json 2>/dev/null')
  if v:shell_error
    echohl ErrorMsg | echom 'runlens: ' . out | echohl None
    return
  endif
  try
    let sessions = json_decode(out)
  catch
    echom 'runlens: no sessions'
    return
  endtry
  echom 'runlens: ' . len(sessions) . ' session(s)'
  for s in sessions
    let id = strpart(get(s, 'session_id', '?'), 0, 8)
    let ev = get(s, 'source_event_count', 0)
    let labels = join(get(s, 'labels', []), ', ')
    echom '  ' . id . '  ' . ev . ' events  ' . labels
  endfor
endfunction

function! s:record()
  let out = system('runlens record start --label vim-' . localtime() . ' --json 2>&1')
  if v:shell_error
    echohl ErrorMsg | echom 'runlens: ' . out | echohl None
  else
    echom 'runlens: recording (' . trim(out) . ')'
  endif
endfunction

function! s:status()
  let out = system('runlens daemon status --json 2>/dev/null')
  if v:shell_error
    echom 'runlens: daemon not running'
  else
    echom 'runlens: ' . trim(out)
  endif
endfunction
