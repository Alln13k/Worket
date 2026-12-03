; Ask Windows to reload icons after install or update, so a taskbar pin
; picks up the current logo instead of a cached one.
!macro NSIS_HOOK_POSTINSTALL
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
!macroend
