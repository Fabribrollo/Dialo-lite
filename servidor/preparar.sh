#!/bin/sh
set -eu
cd "$(dirname "$0")"

docker network inspect web >/dev/null 2>&1 || docker network create web >/dev/null

if [ ! -f dialo/.env ]; then
  umask 077
  sed -e "s/^CLAVE_BASE=.*/CLAVE_BASE=$(openssl rand -hex 24)/" \
      -e "s/^CLAVE_LIVEKIT=.*/CLAVE_LIVEKIT=$(openssl rand -hex 32)/" \
      -e "s/^CODIGO_REGISTRO=.*/CODIGO_REGISTRO=$(openssl rand -hex 5)/" \
      dialo/.env.example > dialo/.env
fi

docker compose -f dialo/compose.yml up -d --build
docker compose -f caddy/compose.yml up -d
echo "Código de registro: $(sed -n 's/^CODIGO_REGISTRO=//p' dialo/.env)"
