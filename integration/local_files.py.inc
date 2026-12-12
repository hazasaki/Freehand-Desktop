# Desktop linked files: keep OS launch separate from authenticated inline playback.
MEDIA_TYPES = {'mp4':'video/mp4','m4v':'video/mp4','mov':'video/quicktime','3gp':'video/3gpp',
               'mkv':'video/x-matroska','webm':'video/webm','avi':'video/x-msvideo','ogv':'video/ogg',
               'mp3':'audio/mpeg','m4a':'audio/mp4','wav':'audio/wav','ogg':'audio/ogg','oga':'audio/ogg',
               'opus':'audio/ogg','flac':'audio/flac','aac':'audio/aac','weba':'audio/webm'}
OPEN_FILES.update('.' + ext for ext in MEDIA_TYPES)


def playback_scope(sid, path):
    key = base64.urlsafe_b64encode(os.fsencode(path)).decode().rstrip('=')
    return f'/api/sessions/{sid}/playback/{key}'


def playback_path(controller, sid, key):
    try:
        raw = base64.b64decode(key + '=' * (-len(key) % 4), altchars=b'-_', validate=True).decode()
    except (ValueError, binascii.Error):
        raise ApiError(400, 'Invalid media path.') from None
    # Recheck session roots and resolved path for every seek, not just at ticket creation.
    path = linked_file(controller, urllib.parse.quote(raw))
    if playback_scope(sid, path) != f'/api/sessions/{sid}/playback/{key}' or path.suffix[1:].lower() not in MEDIA_TYPES:
        raise ApiError(404, 'Media no longer available.')
    return path


def windows_file_action(path, action, target):
    # Enter Windows only after linked_file and the extension/operation allowlists.
    # The path is data, never interpolated as PowerShell code or shell arguments.
    if action == 'browser':
        value = target  # FreeHand's generated loopback HTML preview URL
    else:
        if any(c in str(path) for c in '\\:*?"<>|') or any(p.endswith((' ', '.')) for p in path.parts):
            raise ApiError(415, 'This name cannot be opened by Windows. Use Download or Copy path.')
        converted = subprocess.run(['/usr/bin/wslpath', '-w', str(path)], capture_output=True, timeout=5)
        value = converted.stdout.decode('utf-8', 'replace').rstrip('\r\n')
        if converted.returncode or not value:
            raise ApiError(409, 'Windows could not resolve this path. Use Download or Copy path.')
    payload = base64.b64encode(value.encode()).decode()
    script = "$ErrorActionPreference='Stop'; $p=[Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('" + payload + "')); "
    if action == 'reveal':
        script += r'''[Diagnostics.Process]::Start("$env:SystemRoot\explorer.exe", '/select,"'+$p+'"') | Out-Null'''
    else:
        script += '$i=New-Object Diagnostics.ProcessStartInfo; $i.UseShellExecute=$true; $i.FileName=$p; [Diagnostics.Process]::Start($i) | Out-Null'
    result = subprocess.run(['/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe',
        '-NoProfile', '-NonInteractive', '-WindowStyle', 'Hidden', '-Command', script],
        stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=12)
    if result.returncode:
        raise ApiError(409, 'Windows could not open this file. Use Preview in sidebar, Show in folder or Download.')
