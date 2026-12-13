#!/usr/bin/env bash
# Deploys site/public to tailtest.nerfdev.com: static files served by Caddy from /opt/tailtest-site on the host.
# Needs TAILTEST_SITE_HOST (an ssh target such as root@host). The demo video is not in git: it is fetched from the
# v0.1.0 release first.
set -euo pipefail
cd "$(dirname "$0")"
: "${TAILTEST_SITE_HOST:?set TAILTEST_SITE_HOST to the ssh target}"
[ -f public/demo.mp4 ] || gh release download v0.1.0 -R tuantqse90/tailtest -p Tailtest-demo.mp4 -O public/demo.mp4
ssh "$TAILTEST_SITE_HOST" 'mkdir -p /opt/tailtest-site'
rsync -az --delete public/ "$TAILTEST_SITE_HOST:/opt/tailtest-site/"
ssh "$TAILTEST_SITE_HOST" 'chmod -R a+rX /opt/tailtest-site'
curl -fsS -o /dev/null -w 'tailtest.nerfdev.com %{http_code}\n' https://tailtest.nerfdev.com/
