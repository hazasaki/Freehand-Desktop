"""Run with Freehand's own interpreter after installing the adapter. No real account or model."""
import http.client
import json
import os
from pathlib import Path
import tempfile
import threading
from urllib.parse import quote
import wave
import io


def wav():
    b = io.BytesIO()
    with wave.open(b, 'wb') as w:
        w.setparams((1, 2, 16000, 0, 'NONE', 'not compressed'))
        w.writeframes(b'\x00\x00' * 180000)
    return b.getvalue()


with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    os.environ.clear()
    os.environ.update(HOME=tmp, FREEHAND_HOME=tmp+'/fh', PATH='/usr/bin:/bin')
    from freehand import server, session
    first = session.create(root, interactive=True)
    second = session.create(root, interactive=True)
    httpd, hub = server.make_server(root, 0)
    threading.Thread(target=httpd.serve_forever, daemon=True).start()
    port = httpd.server_port
    origin = f'http://127.0.0.1:{port}'
    prefix = f'/api/sessions/{first.name}/media/'
    auth = {'Authorization': 'Bearer '+hub.token, 'Origin': origin}
    upload = auth | {'Content-Type': 'application/octet-stream'}

    def request(action, path, status, data=None, headers=None):
        c = http.client.HTTPConnection('127.0.0.1', port, timeout=12)
        try:
            c.request(action, path, data, headers or {})
            res = c.getresponse()
            assert res.status == status, (action, status, res.status)
            return res.read()
        finally:
            c.close()

    try:
        blob = wav()
        request('POST', prefix+'wav',403,blob[:100],{'Origin':origin})
        request('POST', prefix+'wav',403,blob[:100],upload | {'Origin':'http://other.invalid'})
        request('POST', prefix+'wav',413,b'x',upload)
        request('POST', prefix+'wav',413,b'',upload | {'Content-Length':str(2**31+1)})
        request('POST', prefix+'wav',400,b'<html>not audio</html>',upload)
        request('POST', prefix+'mp4',400,blob[:100],upload)
        assert not (first/'media').exists()
        result = json.loads(request('POST',prefix+'wav',200,blob,upload))
        stored = Path(result['path'])
        assert stored.parent==first/'media' and stored.read_bytes()==blob
        assert stored.stat().st_mode & 0o077 == 0
        url = prefix+result['filename']
        request('GET',url,403)
        request('GET',url.replace(first.name,second.name),404,headers=auth)
        ticket = json.loads(request('GET','/api/ticket?scope='+quote(url),200,headers=auth))['ticket']
        stream = url+'?ticket='+ticket
        assert request('GET',stream,206,headers={'Range':'bytes=50-512'}) == blob[50:513]
        assert request('GET',stream,206,headers={'Range':'bytes=-512'}) == blob[-512:]
        request('GET',stream,416,headers={'Range':'bytes=99999999-'})
        request('GET',stream.replace(first.name,second.name),403)
        request('GET',prefix+'0'*32+'.wav?ticket='+ticket,403)
        print('PASS: media bytes, permissions, auth, size/format, byte ranges and per-file ticket scope')
    finally:
        httpd.shutdown()
        httpd.server_close()
        hub.html_previews.close()
