; Uninstalling gives back what Flowbit registered in Windows (see src/handlers.rs), unless
; another program has taken it over since. With /UPDATE it all stays.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    ReadRegStr $0 HKCU "Software\Classes\magnet\shell\open\command" ""
    ${If} $0 == '"$INSTDIR\${MAINBINARYNAME}.exe" "%1"'
      DeleteRegKey HKCU "Software\Classes\magnet"
    ${EndIf}

    ReadRegStr $0 HKCU "Software\Classes\Flowbit.torrent\shell\open\command" ""
    ${If} $0 == '"$INSTDIR\${MAINBINARYNAME}.exe" "%1"'
      DeleteRegKey HKCU "Software\Classes\Flowbit.torrent"
      DeleteRegValue HKCU "Software\Classes\.torrent\OpenWithProgids" "Flowbit.torrent"
      ReadRegStr $0 HKCU "Software\Classes\.torrent" ""
      ${If} $0 == "Flowbit.torrent"
        DeleteRegValue HKCU "Software\Classes\.torrent" ""
      ${EndIf}
    ${EndIf}
  ${EndIf}
!macroend
