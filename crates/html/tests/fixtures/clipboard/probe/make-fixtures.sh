#!/bin/bash
# CP-W0: regenerate the clipboard fixtures on a Linux host with Docker (not on a laptop).
# Inputs are our own (gen_inputs.py). LibreOffice and ONLYOFFICE run as separate
# processes in throwaway containers; nothing from them is linked or shipped.
set -euo pipefail
W=${W:-$PWD/work}; OUT=${OUT:-$PWD/out}; PW_MODULES=${PW_MODULES:?path to node_modules with playwright 1.49.1}
IMG=mcr.microsoft.com/playwright:v1.49.1-noble
mkdir -p "$W/lo" "$OUT"; cp probe.mjs capture.html oo.html "$W/"
python3 gen_inputs.py "$W"
# 1. LibreOffice 24.2 (Ubuntu noble package): source HTML -> docx -> html / html+EmbedImages / rtf
docker run --rm -v "$W:/work" -w /work/lo $IMG bash -c '
  apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends libreoffice-writer-nogui >/dev/null
  cp ../sample-source.html . 
  soffice --headless --infilter="HTML (StarWriter)" --convert-to docx:"MS Word 2007 XML" sample-source.html && mv sample-source.docx sample.docx
  soffice --headless --convert-to html:"HTML (StarWriter)" sample.docx
  mkdir -p emb && soffice --headless --convert-to "html:HTML (StarWriter):EmbedImages" --outdir emb sample.docx && mv emb/sample.html sample.embedimages.html
  soffice --headless --convert-to rtf sample.docx'
# 2. ONLYOFFICE Docs (JWT off), its example service stores sample.docx
docker run -d --rm --name cpw0-oo --memory 4g --cpus 2 -p 127.0.0.1:18090:80 -e JWT_ENABLED=false onlyoffice/documentserver:latest   # captured 2026-11-30: latest = 10.0.0-169
sleep 60
docker exec cpw0-oo supervisorctl start ds:example
docker exec cpw0-oo python3 -c 'import json;p="/etc/onlyoffice/documentserver-example/local.json";d=json.load(open(p));d["server"]["exampleUrl"]="http://localhost/example/";json.dump(d,open(p,"w"))'
docker exec cpw0-oo supervisorctl restart ds:example; sleep 5
curl -s http://127.0.0.1:18090/example/ >/dev/null   # creates the per-address storage folder
docker cp "$W/lo/sample.docx" cpw0-oo:/var/lib/onlyoffice/documentserver-example/files/172.17.0.1/cpw0-sample.docx
docker exec cpw0-oo chown -R ds:ds /var/lib/onlyoffice/documentserver-example/files
# 3. Probe: headful Chromium + Firefox on Xvfb (real X11 clipboard); set HEADLESS=1 for headless Chromium
docker run --rm --network host --ipc host -v "$W:/work" -v "$OUT:/out" -v "$PW_MODULES:/work/node_modules:ro" -w /work \
  -e OO_URL=http://127.0.0.1:18091/oo.html -e ONLY="${ONLY:-synthetic,onlyoffice,firefox}" -e DISPLAY=:47 $IMG \
  bash -c 'Xvfb :47 -screen 0 1600x1000x24 -nolisten tcp >/dev/null 2>&1 & sleep 2; node probe.mjs'
docker stop cpw0-oo
