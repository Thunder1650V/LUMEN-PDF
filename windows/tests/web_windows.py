"""Exercise the web workflow against a local-only server and a synthetic PDF."""
import io, os, sys, json, threading, subprocess
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from reportlab.pdfgen.canvas import Canvas

exe, dest = [Path(arg).resolve() for arg in sys.argv[1:3]]
dest.mkdir()
data = io.BytesIO()
pdf = Canvas(data, pagesize=(600,800))
pdf.setFont("Helvetica-Bold",30)
pdf.drawString(60,730,"Link test")
pdf.setFont("Helvetica",18)
pdf.drawString(60,620,"Open the LUMEN website")
pdf.linkURL("https://example.org/lumen",(45,590,555,650))
pdf.drawString(60,520,"Continue on page two")
pdf.linkRect("Next","second",(45,490,555,550),relative=0)
pdf.drawString(60,420,"https://example.org/plain.pdf")
pdf.drawString(60,320,"Invalid scheme")
pdf.linkURL("file:///C:/ignored.txt",(45,290,555,350))
pdf.showPage()
pdf.bookmarkPage("second")
pdf.drawString(60,640,"Second page")
pdf.save()
body = data.getvalue()
requests = []

class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        requests.append(self.path)
        if self.path == '/start':
            self.send_response(302)
            self.send_header("Location", "/guide.pdf?test=one%20two")
            self.end_headers()
        elif self.path == '/guide.pdf?test=one%20two':
            self.send_response(200)
            self.send_header("Content-Type", "application/pdf")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
        else:
            self.send_error(404)

with ThreadingHTTPServer(("127.0.0.1",0),Handler) as server:
    threading.Thread(target=server.serve_forever,daemon=True).start()
    (dest/'web-test-port').write_text(str(server.server_port))
    (dest/'ui').touch()
    (dest/'settings.json').write_text(json.dumps(dict(performance=0,theme=2,restore=False)))
    env=dict(os.environ,LUMEN_TEST_DIR=str(dest),LUMEN_RUST_DATA=str(dest))
    try:
        subprocess.run([exe],cwd=dest,env=env,timeout=28,check=True)
    finally:
        server.shutdown()
print('requests', requests)
for name in ('stage','error','target','found','complete','graphics.txt'):
    if (dest/name).exists():
        print(name,(dest/name).read_text(encoding='utf8'))
assert requests == ['/start','/guide.pdf?test=one%20two']
assert (dest/'target').read_text()=='https://example.org/lumen'
assert 'example.org/plain.pdf' in (dest/'found').read_text()
assert 'file:' not in (dest/'found').read_text()
assert (dest/'complete').read_text()=='Internal destination 2'
saved=list((dest/'Web PDFs').iterdir())
assert len(saved)==1 and saved[0].suffix=='.pdf' and saved[0].read_bytes()==body
assert '127.0.0.1' not in (dest/'settings.json').read_text()
print("Web checks passed")
